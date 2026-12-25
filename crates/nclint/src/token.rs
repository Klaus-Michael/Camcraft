//! Tokenizer for word-address NC programs (RS-274 / ISO 6983 block format: an
//! address letter followed by a number). Written from the public standards.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use serde::Deserialize;
/// The dialect of a control's program text, and with it the tokenizer that
/// reads it.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Dialect {
    /// RS-274 / ISO 6983 word-address blocks, read by [`crate::token`].
    #[default]
    WordAddress,
    /// Heidenhain TNC ISO (DIN/ISO) blocks, read by [`crate::heidenhain`].
    HeidenhainIso,
}

/// One address word, for example `X-12.5`.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub letter: char,
    /// The number, or `None` for a macro expression (`#100`, `[..]`) or a
    /// malformed word (see [`Block::format_issues`]).
    pub value: Option<f64>,
    /// The number was written with a decimal point.
    pub has_decimal: bool,
    /// The word as written (upper case, no spaces).
    pub raw: String,
    /// For a parameter assignment (`Q200=+0` in the Heidenhain ISO dialect,
    /// read by [`crate::heidenhain`]): the parameter number. `None` for every
    /// other word.
    pub param: Option<i64>,
}

/// One block (line) of the program.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    /// 1-based line number in the file.
    pub line: usize,
    /// The line as written (trimmed), for findings.
    pub text: String,
    pub words: Vec<Word>,
    /// The line holds a macro statement (`IF`, `GOTO`, `#1=..`) that this
    /// tokenizer does not evaluate; rules skip such blocks.
    pub is_macro: bool,
    /// The line is a `%` tape marker.
    pub is_percent: bool,
    /// Word-format problems found while tokenizing (text, raw word).
    pub format_issues: Vec<(FormatIssue, String)>,
    /// The codes with a text in round brackets directly after them. The text
    /// is a comment, or for some codes a file name (Mach3 `M98 (part.tap)`).
    pub bracketed: Vec<Code>,
}

/// A word-format problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatIssue {
    /// An address letter with no number after it.
    NoNumber,
    /// More than one decimal point in one word.
    TwoDecimalPoints,
    /// A number or sign with no address letter before it.
    NoAddress,
}

/// A G or M code as letter plus the number times ten (`G43.4` is `('G', 434)`),
/// so that codes compare exactly.
pub type Code = (char, i64);

/// Parses a code written as `G01`, `G43.4` or `M6`.
pub fn parse_code(s: &str) -> Result<Code, String> {
    let s = s.trim().to_ascii_uppercase();
    let mut chars = s.chars();
    let letter = chars.next().ok_or_else(|| "empty code".to_string())?;
    let num: f64 = chars
        .as_str()
        .parse()
        .map_err(|_| format!("bad code `{s}`: expected a letter and a number"))?;
    Ok((letter, (num * 10.0).round() as i64))
}

impl Word {
    /// This word as a code, when it has a number.
    pub fn code(&self) -> Option<Code> {
        self.value.map(|v| (self.letter, (v * 10.0).round() as i64))
    }
}

impl Block {
    /// The first word with this letter.
    pub fn word(&self, letter: char) -> Option<&Word> {
        self.words.iter().find(|w| w.letter == letter)
    }

    /// The block has a word with this letter.
    pub fn has(&self, letter: char) -> bool {
        self.word(letter).is_some()
    }

    /// The block holds this G or M code.
    pub fn has_code(&self, code: Code) -> bool {
        self.words.iter().any(|w| w.code() == Some(code))
    }

    /// The codes with this letter, in order.
    pub fn codes(&self, letter: char) -> impl Iterator<Item = Code> + '_ {
        self.words
            .iter()
            .filter(move |w| w.letter == letter)
            .filter_map(Word::code)
    }
}

/// Splits a program into blocks, one per line.
pub fn tokenize(text: &str) -> Vec<Block> {
    tokenize_with(text, &[])
}

/// Like [`tokenize`], and skips the bare `keywords` (upper case) of a control
/// instead of treating their block as a macro statement.
pub fn tokenize_with(text: &str, keywords: &[String]) -> Vec<Block> {
    text.lines()
        .enumerate()
        .map(|(i, line)| tokenize_line(i + 1, line, keywords))
        .collect()
}

/// Like [`tokenize_with`]; a line that starts with `mark` (the Okuma OSP `$`) adds
/// its words to the block before it. The block keeps the number of its first line.
pub fn tokenize_joined(text: &str, keywords: &[String], mark: Option<char>) -> Vec<Block> {
    join_continuations(tokenize_with(text, keywords), mark, &mut 0)
}

/// The join of [`tokenize_joined`]. `looked` counts the blocks that the search for the block
/// before a continuation line looked at (a test pins that it stays linear in the lines).
fn join_continuations(blocks: Vec<Block>, mark: Option<char>, looked: &mut usize) -> Vec<Block> {
    let Some(mark) = mark else { return blocks };
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    // The last block that holds words, a macro or `%`: an empty line or a comment between
    // the two lines is not the block.
    let mut last: Option<usize> = None;
    for b in blocks {
        let holds = b.is_percent || b.is_macro || !b.words.is_empty();
        if b.text.starts_with(mark)
            && let Some(i) = last
            && !out[i].is_percent
        {
            *looked += 1;
            let prev = &mut out[i];
            prev.text = format!("{} {}", prev.text, b.text);
            prev.words.extend(b.words);
            prev.is_macro |= b.is_macro;
            for (issue, raw) in b.format_issues {
                let rest = raw.trim_start_matches(mark).trim();
                if !rest.is_empty() {
                    prev.format_issues.push((issue, rest.to_string()));
                }
            }
        } else {
            if holds {
                last = Some(out.len());
            }
            out.push(b);
        }
    }
    out
}

/// The number of blocks that the join looked at for a program (see [`join_continuations`]).
#[cfg(test)]
pub(crate) fn join_looked(text: &str, mark: char) -> usize {
    let mut looked = 0;
    join_continuations(tokenize_with(text, &[]), Some(mark), &mut looked);
    looked
}

fn tokenize_line(line_no: usize, line: &str, keywords: &[String]) -> Block {
    let mut block = Block {
        line: line_no,
        text: line.trim().to_string(),
        ..Block::default()
    };
    let upper = line.to_ascii_uppercase();
    if upper.trim() == "%" {
        block.is_percent = true;
        return block;
    }
    let chars: Vec<char> = upper.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '(' => {
                let start = i + 1;
                while i < chars.len() && chars[i] != ')' {
                    i += 1;
                }
                let named = i < chars.len() && chars[start..i].iter().any(|c| !c.is_whitespace());
                if named && let Some(code) = block.words.last().and_then(Word::code) {
                    block.bracketed.push(code);
                }
                i += 1;
            }
            ';' => break,
            ' ' | '\t' | '\r' | ',' => i += 1,
            '/' if block.words.is_empty() => i += 1,
            '#' | '[' | '=' => {
                block.is_macro = true;
                break;
            }
            c if c.is_ascii_alphabetic() => {
                if chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic()) {
                    let end = chars[i..]
                        .iter()
                        .position(|c| !c.is_ascii_alphabetic())
                        .map_or(chars.len(), |n| i + n);
                    let run: String = chars[i..end].iter().collect();
                    let bare = !chars
                        .get(end)
                        .is_some_and(|n| n.is_ascii_alphanumeric() || *n == '=' || *n == '[');
                    if bare && keywords.iter().any(|k| k.eq_ignore_ascii_case(&run)) {
                        i = end;
                        continue;
                    }
                    // A keyword such as IF, GOTO, WHILE or DPRNT.
                    block.is_macro = true;
                    break;
                }
                i = read_word(&chars, i, &mut block);
            }
            _ => {
                let start = i;
                while i < chars.len() && !chars[i].is_ascii_alphabetic() && chars[i] != '(' {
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

/// Reads the word whose letter is at `i`; returns the index after it.
fn read_word(chars: &[char], i: usize, block: &mut Block) -> usize {
    let letter = chars[i];
    let mut j = i + 1;
    while j < chars.len() && chars[j] == ' ' {
        j += 1;
    }
    if matches!(chars.get(j), Some('#') | Some('[')) {
        block.is_macro = true;
        block.words.push(Word {
            letter,
            value: None,
            has_decimal: false,
            raw: letter.to_string(),
            param: None,
        });
        return chars.len();
    }
    let start = j;
    if matches!(chars.get(j), Some('+') | Some('-')) {
        j += 1;
    }
    while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
        j += 1;
    }
    let num: String = chars[start..j].iter().collect();
    let raw = format!("{letter}{num}");
    let dots = num.matches('.').count();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Tokenizes one line with no control keywords.
    fn tokenize_line(line_no: usize, line: &str) -> Block {
        super::tokenize_line(line_no, line, &[])
    }

    #[test]
    fn keywords_are_skipped_and_other_words_make_a_macro() {
        let kw = ["NORM".to_string()];
        let b = super::tokenize_line(1, "N90 G1 G41 NORM X5 F800", &kw);
        assert!(!b.is_macro);
        assert!(b.words.iter().any(|w| w.raw == "X5"));
        assert!(super::tokenize_line(1, "G1 KONT X5", &kw).is_macro);
        assert!(super::tokenize_line(1, "G1 NORM=1 X5", &kw).is_macro);
        assert!(tokenize_line(1, "G1 NORM X5").is_macro);
    }

    #[test]
    fn words_comments_and_decimals() {
        let b = tokenize_line(3, "N10 G01 X-1.5 Y2 (cut) F300.");
        assert_eq!(b.line, 3);
        let raws: Vec<&str> = b.words.iter().map(|w| w.raw.as_str()).collect();
        assert_eq!(raws, ["N10", "G01", "X-1.5", "Y2", "F300."]);
        assert!(!b.word('Y').is_some_and(|w| w.has_decimal));
        assert_eq!(b.word('X').and_then(|w| w.value), Some(-1.5));
        assert!(b.has_code(('G', 10)));
    }

    #[test]
    fn codes_with_fraction() {
        assert_eq!(parse_code("G43.4"), Ok(('G', 434)));
        assert_eq!(parse_code("m6"), Ok(('M', 60)));
        assert!(parse_code("G").is_err());
    }

    #[test]
    fn format_issues() {
        let b = tokenize_line(1, "G01 X Y1..2 5");
        let kinds: Vec<FormatIssue> = b.format_issues.iter().map(|f| f.0).collect();
        assert_eq!(
            kinds,
            [
                FormatIssue::NoNumber,
                FormatIssue::TwoDecimalPoints,
                FormatIssue::NoAddress
            ]
        );
    }

    #[test]
    fn macro_and_percent() {
        assert!(tokenize_line(1, "#100=2.").is_macro);
        assert!(tokenize_line(1, "IF [#1 GT 2] GOTO 5").is_macro);
        assert!(tokenize_line(1, "G01 X#100").is_macro);
        assert!(tokenize_line(1, " % ").is_percent);
    }
}

#[cfg(test)]
#[path = "join_tests.rs"]
mod join_tests;
