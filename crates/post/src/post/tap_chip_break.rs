//! The chip-break tap gate of the post engine (#3482): a tap cycle
//! record that carries a peck (`CYCLE TAP ... Q n`, n > 0) is a rigid tap
//! that backs out of its thread between pecks. Only a post script that
//! declares `tapChipBreak = true` gets it without a refusal; each other
//! script is refused the cycle by name, and so is a floating-holder tap
//! with a peck on each script.
//!
//! Provenance: our own stream word (`docs/CNC-INTERMEDIATE.md`). Why the
//! gate is here and not in each script: a back-out inside a formed
//! thread is safe only while the control holds the feed to the spindle
//! turn (rigid tapping), and a script that does not know the peck would
//! post a plain tap, or a word that its control reads another way. The
//! control facts are in `docs/decisions/3482-tap-chip-break.md`.

use super::cnc::CycleRec;
use super::js::Script;
use crate::cl::CycleKind;

/// The manifest flag that a script sets to voice a chip-break tap.
pub const FLAG: &str = "tapChipBreak";

/// True for a tap cycle record that asks for chip-break pecks.
#[must_use]
pub fn asks(c: &CycleRec) -> bool {
    matches!(c.kind, CycleKind::Tap | CycleKind::FloatingTap) && c.peck > 0.0
}

/// The refusal for the chip-break tap `c` through script `s`, or `None`
/// when the script voices it. A floating-holder tap is refused on each
/// script: the holder lets the tap leave the spindle's pitch, so a
/// back-out is not held to the thread.
pub fn refusal(s: &mut Script, c: &CycleRec, op: &str) -> Option<String> {
    if !asks(c) {
        return None;
    }
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    if c.kind == CycleKind::FloatingTap {
        return Some(format!(
            "{who}is a floating-holder tap with a chip-break peck - refused: a floating holder does not hold \
             the tap to the spindle turn, so a back-out can damage the thread; use a rigid chip-break tap or a plain tap"
        ));
    }
    let declared = s
        .eval_src(&format!("typeof {FLAG} !== \"undefined\" && {FLAG} === true"))
        .is_ok_and(|v| super::js::is_true(&v));
    (!declared).then(|| unvoiced(&who))
}

/// The refusal for a chip-break tap through a script without
/// `tapChipBreak = true`. `who` is the `operation <name>: ` prefix.
#[must_use]
pub fn unvoiced(who: &str) -> String {
    format!(
        "{who}is a chip-break tap (a rigid tap with a peck), but this post script does not declare {FLAG} - \
         it would post a plain tap, or a peck that its control does not hold to the spindle; use a post that \
         writes a chip-break rigid tapping cycle (the Fanuc post with its rigid tap M29 option), or choose the plain tap cycle"
    )
}
