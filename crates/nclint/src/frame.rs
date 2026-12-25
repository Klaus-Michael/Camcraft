//! The two whole-program checks that run after the block pass: the end code
//! and the Heidenhain ISO frame. Provenance: RS-274 / ISO 6983 for the end
//! code; HEIDENHAIN TNC 640 User's Manual, ISO Programming (ID 892909-2C),
//! p93 for the frame. Our own design (CamCraftLabs#9).
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use crate::check::show;
use crate::rules::codes;
use crate::token::Block;

/// The end-code violation, if any: the program has none of the end codes and,
/// when `or_percent`, is not wrapped in two `%` lines. Returns the line to
/// report on and the message.
pub fn program_end(
    blocks: &[Block],
    end_codes: &[String],
    or_percent: bool,
) -> Option<(usize, String)> {
    let c = codes(end_codes);
    let ended = blocks
        .iter()
        .any(|b| !b.is_macro && c.iter().any(|&x| b.has_code(x)));
    let percents = blocks.iter().filter(|b| b.is_percent).count();
    if ended || (or_percent && percents >= 2) {
        return None;
    }
    let names: Vec<String> = c.into_iter().map(show).collect();
    Some((
        report_line(blocks),
        format!("program has no end code ({})", names.join(", ")),
    ))
}

/// The frame violation, if any: the program opens with a `%` header line and
/// closes with the `N99999999 %` end block. Returns the line to report on and
/// the message. Edge case, harmless: a program with no G or M block at all
/// passes when its first line is a `%` header (there is nothing to frame
/// around), e.g. a lone `%P G71 *`.
pub fn program_frame(blocks: &[Block]) -> Option<(usize, String)> {
    // The `%` header and the `N99999999 %` end block frame the program;
    // comment lines carry no G or M word and do not count.
    let marks: Vec<&Block> = blocks.iter().filter(|b| b.is_percent).collect();
    let cmds: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.words.iter().any(|w| w.letter == 'G' || w.letter == 'M'))
        .collect();
    let opens = !marks.is_empty()
        && cmds
            .first()
            .is_none_or(|h| marks.iter().any(|m| m.line < h.line));
    let closes = cmds.last().is_none_or(|t| {
        marks
            .iter()
            .any(|m| m.line > t.line && m.text.contains("N99999999"))
    });
    if opens && closes {
        return None;
    }
    Some((
        report_line(blocks),
        "program does not open with a % header and close with the N99999999 % end block"
            .to_string(),
    ))
}

/// An empty program has no block: report line 1, not line 0.
fn report_line(blocks: &[Block]) -> usize {
    blocks.last().map_or(1, |b| b.line.max(1))
}
