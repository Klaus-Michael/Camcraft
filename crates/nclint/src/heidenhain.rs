//! Tokenizer for Heidenhain TNC ISO (DIN/ISO) programs, the dialect that
//! CamCraft's `heidenhain` post writes. Written from the public HEIDENHAIN
//! TNC 640 User's Manual, ISO Programming (NC Software 34059x-18, ID
//! 892909-2C; behaviour only, no manual text): an ISO program opens with a
//! `%` header line and closes with the `N99999999 %` end block (p93, p95),
//! and each block is one numbered line of words ending in `*` (p634). The
//! cycle blocks and their `Q<number>=<value>` parameter words come from the
//! manual family's Programming of Machining Cycles (ID 1303406-23, p78 ff).
//! Blocks, words and findings are the ones of [`crate::token`], so the rules
//! and the modal state read them unchanged.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use crate::token::{Block, FormatIssue, Word};

/// Splits a Heidenhain ISO program into blocks, one per line.
pub fn tokenize(text: &str) -> Vec<Block> {
    text.lines()
        .enumerate()
        .map(|(i, line)| tokenize_line(i + 1, line))
        .collect()
}

fn tokenize_line(line_no: usize, line: &str) -> Block {
    let mut block = Block {
        line: line_no,
        text: line.trim().to_string(),
        ..Block::default()
    };
    let upper = line.to_ascii_uppercase();
    // The `%` header and the `N99999999 %` end block carry the program name
    // and the unit word, not machining words: they are program markers, and
    // no rule reads them block by block. Only a line that opens the program
    // marker is one: a `%` inside the line (a comment from a name such as
    // `; 100% feed`) is text, and the block is still read.
    if is_program_marker(&upper) {
        block.is_percent = true;
        return block;
    }
    let chars: Vec<char> = upper.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '(' => {
                while i < chars.len() && chars[i] != ')' {
                    i += 1;
                }
                i += 1;
            }
            ';' => break,
            // The `*` ends the block; it is not a word of its own.
            ' ' | '\t' | '\r' | ',' | '*' => i += 1,
            '/' if block.words.is_empty() => i += 1,
            '#' | '[' | '=' => {
                block.is_macro = true;
                break;
            }
            c if c.is_ascii_alphabetic() => {
                if chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic()) {
                    // A multi-letter word (a Klartext word left in the
                    // program, a typo): this tokenizer does not read it.
                    block.is_macro = true;
                    break;
                }
                i = read_word(&chars, i, &mut block);
            }
            _ => {
                let start = i;
                while i < chars.len()
                    && !chars[i].is_ascii_alphabetic()
                    && chars[i] != '('
                    && chars[i] != '*'
                {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                block
                    .format_issues
                    .push((FormatIssue::NoAddress, raw.trim().to_string()));
            }
        }
    }
    block
}

/// A line is a program marker only when it opens with `%`, or with
/// `N99999999 %` before any comment starts: a `%` later in the line (in a
/// `;` or `( )` comment) is text, not a marker.
fn is_program_marker(upper: &str) -> bool {
    let trimmed = upper.trim_start();
    if trimmed.starts_with('%') {
        return true;
    }
    let code = trimmed.split([';', '(']).next().unwrap_or(trimmed);
    let mut words = code.split_whitespace();
    // The end block writes the `%` without a space: `N99999999 %VMC_3-AXIS`.
    words.next() == Some("N99999999") && words.next().is_some_and(|w| w.starts_with('%'))
}

/// Reads the word whose letter is at `i`, or the parameter assignment
/// `Q200=+0` that starts there; returns the index after it.
fn read_word(chars: &[char], i: usize, block: &mut Block) -> usize {
    let letter = chars[i];
    let mut j = i + 1;
    while j < chars.len() && chars[j] == ' ' {
        j += 1;
    }
    let start = j;
    if matches!(chars.get(j), Some('+') | Some('-')) {
        j += 1;
    }
    let mut dots = 0;
    while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
        dots += usize::from(chars[j] == '.');
        j += 1;
    }
    let num: String = chars[start..j].iter().collect();
    // A parameter assignment: the number before the `=` is the parameter.
    if chars.get(j) == Some(&'=')
        && let Ok(param) = num.parse::<i64>()
    {
        return read_assignment(chars, j + 1, letter, param, block);
    }
    let raw = format!("{letter}{num}");
    let value = if !num.chars().any(|c| c.is_ascii_digit()) {
        block
            .format_issues
            .push((FormatIssue::NoNumber, raw.clone()));
        None
    } else if dots > 1 {
        block
            .format_issues
            .push((FormatIssue::TwoDecimalPoints, raw.clone()));
        None
    } else {
        num.parse().ok()
    };
    block.words.push(Word {
        letter,
        value,
        has_decimal: dots > 0,
        raw,
        param: None,
    });
    j
}

/// Reads the value of a parameter assignment; `eq` is the index after the
/// `=`. The right-hand side of a cycle parameter is a number (a keyword such
/// as `PREDEF` is not read here and shows up as a format issue).
fn read_assignment(
    chars: &[char],
    eq: usize,
    letter: char,
    param: i64,
    block: &mut Block,
) -> usize {
    let mut j = eq;
    while j < chars.len() && chars[j] == ' ' {
        j += 1;
    }
    let start = j;
    if matches!(chars.get(j), Some('+') | Some('-')) {
        j += 1;
    }
    let mut dots = 0;
    while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
        dots += usize::from(chars[j] == '.');
        j += 1;
    }
    let num: String = chars[start..j].iter().collect();
    let raw = format!("{letter}{param}={num}");
    let (value, issue) = if !num.chars().any(|c| c.is_ascii_digit()) {
        (None, Some(FormatIssue::NoNumber))
    } else if dots > 1 {
        (None, Some(FormatIssue::TwoDecimalPoints))
    } else {
        (num.parse().ok(), None)
    };
    if let Some(issue) = issue {
        block.format_issues.push((issue, raw.clone()));
    }
    block.words.push(Word {
        letter,
        value,
        has_decimal: dots > 0,
        raw,
        param: Some(param),
    });
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_end_block_are_program_markers() {
        let blocks = tokenize("%VMC_3-AXIS G71 *\nN10 G01 X+5*\nN99999999 %VMC_3-AXIS G71 *\n");
        assert_eq!(blocks.len(), 3);
        assert!(blocks[0].is_percent && blocks[0].words.is_empty());
        assert!(!blocks[1].is_percent);
        assert!(blocks[2].is_percent && blocks[2].words.is_empty());
        assert_eq!(blocks[1].text, "N10 G01 X+5*");
    }

    #[test]
    fn a_percent_inside_a_comment_is_not_a_marker() {
        // Probe from the review: a `%` in a comment (an operation or setup
        // name) is text; the block is still read, so its rules still fire.
        let b = super::tokenize_line(10, "N10 G200 ; 100% feed*");
        assert!(!b.is_percent);
        let raws: Vec<&str> = b.words.iter().map(|w| w.raw.as_str()).collect();
        assert_eq!(raws, ["N10", "G200"]);
        let b = super::tokenize_line(5, "N5 ; STEPOVER 40%*");
        assert!(!b.is_percent);
        let raws: Vec<&str> = b.words.iter().map(|w| w.raw.as_str()).collect();
        assert_eq!(raws, ["N5"]);
        // The real markers are still markers, wherever the comment is.
        assert!(super::tokenize_line(1, "%VMC_3-AXIS G71 ; name*").is_percent);
        assert!(super::tokenize_line(2, "N99999999 %VMC_3-AXIS G71 *").is_percent);
    }

    #[test]
    fn signed_words_and_block_ends() {
        let b = super::tokenize_line(7, "N70 G00 G40 G90 Z+5*");
        let raws: Vec<&str> = b.words.iter().map(|w| w.raw.as_str()).collect();
        assert_eq!(raws, ["N70", "G00", "G40", "G90", "Z+5"]);
        assert_eq!(b.word('Z').and_then(|w| w.value), Some(5.0));
        assert!(b.format_issues.is_empty(), "{:?}", b.format_issues);
        let b = super::tokenize_line(1, "N100 G01 X-1.5 Y+2 Z-2 F500*");
        assert_eq!(b.word('X').and_then(|w| w.value), Some(-1.5));
        assert!(b.format_issues.is_empty());
    }

    #[test]
    fn comments_are_not_words() {
        let b = super::tokenize_line(1, "N10 ; SETUP: Setup1*");
        let raws: Vec<&str> = b.words.iter().map(|w| w.raw.as_str()).collect();
        assert_eq!(raws, ["N10"]);
        assert!(b.format_issues.is_empty());
        let b = super::tokenize_line(2, "(VMC 3-AXIS)");
        assert!(b.words.is_empty() && !b.is_macro && b.format_issues.is_empty());
    }

    #[test]
    fn parameter_assignments() {
        let b = super::tokenize_line(3, "N100 G200 Q200=+2 Q201=-8 Q239=+1.5*");
        assert!(!b.is_macro);
        assert!(b.format_issues.is_empty(), "{:?}", b.format_issues);
        let q: Vec<&Word> = b.words.iter().filter(|w| w.letter == 'Q').collect();
        assert_eq!(q.len(), 3);
        assert_eq!(q[0].param, Some(200));
        assert_eq!(q[0].value, Some(2.0));
        assert_eq!(q[0].raw, "Q200=+2");
        assert_eq!(q[1].param, Some(201));
        assert_eq!(q[1].value, Some(-8.0));
        assert_eq!(q[2].param, Some(239));
        assert_eq!(q[2].value, Some(1.5));
        assert!(q[2].has_decimal);
        assert!(b.has_code(('G', 2000)));
    }

    #[test]
    fn bad_words_are_format_issues() {
        let b = super::tokenize_line(1, "N10 G01 X");
        assert_eq!(
            b.format_issues.iter().map(|f| f.0).collect::<Vec<_>>(),
            [FormatIssue::NoNumber]
        );
        let b = super::tokenize_line(2, "N10 G01 5*");
        assert_eq!(
            b.format_issues.iter().map(|f| f.0).collect::<Vec<_>>(),
            [FormatIssue::NoAddress]
        );
        let b = super::tokenize_line(3, "N10 G200 Q200=PREDEF*");
        assert_eq!(
            b.format_issues.iter().map(|f| f.0).collect::<Vec<_>>(),
            [FormatIssue::NoNumber]
        );
        assert!(super::tokenize_line(4, "N10 CYCL DEF 200").is_macro);
    }

    #[test]
    fn a_representative_program_has_no_parse_problem() {
        let text = "\
%VMC_3-AXIS G71 *
N10 ; SETUP: Setup1*
N20 T1 G17 S4500*
N30 M3*
N40 G00 G40 G90 Z+5*
N50 G00 X-5 Y+5*
N60 G01 X-5 Y+5 Z-2 F100*
N70 G02 X+45 Y+13 Z-2 I+0 J+8 F500*
N80 G200 Q200=+2 Q201=-8 Q206=+60 Q202=+4 Q203=+0 Q204=+2 Q210=+0 Q211=+0 Q395=+0*
N90 G00 X+10 Y+10 Z+0 M99*
N100 G247 Q339=1*
N110 M9*
N120 M5*
N130 M2*
N99999999 %VMC_3-AXIS G71 *
";
        let blocks = tokenize(text);
        for b in &blocks {
            assert!(
                b.format_issues.is_empty(),
                "line {}: {:?}",
                b.line,
                b.format_issues
            );
            assert!(!b.is_macro, "line {} is a macro: {}", b.line, b.text);
        }
    }
}
