//! Tests of the continuation join of `tokenize_joined` (#7596). Our own test programs.

use super::*;

#[test]
fn a_mark_line_joins_the_block_before_it_across_blank_and_comment_lines() {
    let text = "G01 X1.\n\n; note\n(note)\n$ Y2.\nG00 Z5.\n";
    let blocks = tokenize_joined(text, &[], Some('$'));
    let lines: Vec<(usize, &str)> = blocks.iter().map(|b| (b.line, b.text.as_str())).collect();
    assert_eq!(
        lines,
        [
            (1, "G01 X1. $ Y2."),
            (2, ""),
            (3, "; note"),
            (4, "(note)"),
            (6, "G00 Z5.")
        ]
    );
    let letters: Vec<char> = blocks[0].words.iter().map(|w| w.letter).collect();
    assert_eq!(letters, ['G', 'X', 'Y']);
    // No mark set: the same line is its own block.
    assert_eq!(tokenize_joined(text, &[], None).len(), 6);
    // A mark line after `%` or at the start of the program stands alone.
    assert_eq!(tokenize_joined("%\n$ X1.\n", &[], Some('$')).len(), 2);
    assert_eq!(tokenize_joined("$ X1.\n", &[], Some('$')).len(), 1);
}

#[test]
fn the_join_looks_at_one_block_per_mark_line_not_at_every_blank_line_before_it() {
    // 200 000 blank lines, then 1 000 continuation lines: the old join walked back over every
    // blank line for each line (about 2 * 10^10 steps); the count is now one per mark line.
    let blanks = 200_000;
    let marks = 1_000;
    let mut text = String::from("G01 X1.\n");
    text.push_str(&"\n".repeat(blanks));
    for _ in 0..marks {
        text.push_str("$ Y2.\n");
    }
    assert_eq!(join_looked(&text, '$'), marks);
    // The time bound is loose (the old join needs a minute here); the count is the pin.
    let start = std::time::Instant::now();
    let blocks = tokenize_joined(&text, &[], Some('$'));
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
    assert_eq!(blocks.len(), 1 + blanks);
    assert_eq!(blocks[0].words.len(), 2 + marks);
}
