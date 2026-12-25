//! When a trigger code of a rule applies to a block: written in it, or the active motion
//! mode of RS-274 / ISO 6983 (modal groups), with an arc that has no end point. Our own design.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use crate::rules::When;
use crate::state::{Modal, moves_axis};
use crate::token::{Block, Code};

/// The block commands an arc with no X, Y or Z: its motion code is written, or the arc is
/// modal and the block has I/J/K, a radius P (a vector word while G43 is on, so not read
/// then) or a rotary axis. In a modal block each G code must be one that takes none of
/// these words (plane, units, distance, feed, acceleration, offsets, exact stop), so the
/// words of another command (a macro call, G12) are not an arc's.
fn arc_without_xyz(block: &Block, modal: &Modal) -> bool {
    let no_arc_words = |n| {
        matches!(n, 90 | 170 | 180 | 190 | 400 | 410 | 420 | 430 | 440 | 441)
            || matches!(n, 450..=452 | 460 | 490 | 500 | 540..=593 | 600 | 610..=612)
            || matches!(n, 620 | 630 | 640 | 670 | 690 | 700 | 710 | 900 | 910)
            || matches!(n, 930 | 940 | 950 | 960 | 970 | 971)
    };
    let arc_words = || "IJKABC".chars().any(|l| block.has(l)) || (block.has('P') && !modal.g43);
    modal.block_motion(block).is_some()
        || (arc_words() && block.codes('G').all(|(_, n)| no_arc_words(n)))
}

/// A code of `later` is the last of `code` and `later` written in the block: the control
/// runs only that later one-shot code, so `code` does not execute.
pub(crate) fn superseded(block: &Block, code: Code, later: &[Code]) -> bool {
    let last = block
        .words
        .iter()
        .filter_map(|w| w.code())
        .rfind(|c| *c == code || later.contains(c));
    last.is_some_and(|c| c != code)
}

/// The trigger code that applies to this block (`modal` is the state after the block).
pub(crate) fn triggered(
    block: &Block,
    modal: &Modal,
    triggers: &[Code],
    when: When,
) -> Option<Code> {
    if when == When::InBlock {
        return triggers.iter().copied().find(|c| block.has_code(*c));
    }
    let m = modal.motion?;
    let applies = match when {
        When::Arc if !"XYZ".chars().any(|l| block.has(l)) => arc_without_xyz(block, modal),
        _ => moves_axis(block) && !modal.own_axis_words(block),
    };
    (triggers.contains(&m) && applies).then_some(m)
}
