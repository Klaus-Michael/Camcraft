//! The tap-hand word of the intermediate stream (#5137): a section
//! whose tap cuts a left-hand thread states `PARAM TapHand left` before
//! it opens, and a post script that cannot write a left-hand tapping
//! cycle is refused the section by name.
//! It also holds the other hand word of a section, the reverse (M04)
//! spindle of a left-hand-cut thread mill (#988).
//!
//! Provenance: our own stream word (`docs/CNC-INTERMEDIATE.md`); the
//! need for a separate left-hand tapping cycle is the RS-274 / ISO 6983
//! pair of a right-hand (G84) and a left-hand (G74) tapping cycle, read
//! for behaviour only.

use serde_json::json;

use super::cnc::Record;

/// The PARAM name of the tap-hand word.
pub const PARAM: &str = "TapHand";

/// State that the section's tap cuts a left-hand thread: the
/// `TapHand left` PARAM goes in before the section opens, once. A post
/// script that does not declare `leftHandTapping = true` then refuses
/// the section by name instead of tapping it right-hand (G84).
pub fn ask_left(records: &mut Vec<Record>) {
    if records.iter().any(|r| matches!(r, Record::Param { name, .. } if name == PARAM)) {
        return;
    }
    let at = records.iter().position(|r| matches!(r, Record::Section { begin: true })).unwrap_or(records.len());
    records.insert(at, Record::Param { name: PARAM.into(), value: json!("left") });
}

/// True for a `TapHand` value that asks for a left-hand tap. Any value
/// other than `right` counts, so an unknown word is never read as the
/// right hand.
#[must_use]
pub fn asks_left(value: &serde_json::Value) -> bool {
    value.as_str() != Some("right")
}

/// The refusal for a left-hand tap through a script without
/// `leftHandTapping = true`.
#[must_use]
pub fn unvoiced(op: &str) -> String {
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    format!(
        "{who}is a left-hand tap, but this post script does not declare leftHandTapping - it would \
         tap the thread right-hand (G84); use a post that writes a left-hand tapping cycle (G74)"
    )
}

/// Ask for a reverse (M04) spindle on one operation's records (#988: a
/// left-hand-cut thread mill): the `MillSpindle reverse` PARAM goes in
/// before the section opens, once. A post script that does not declare
/// `millSpindleReverse` then refuses the section by name instead of
/// turning the cutter backwards under M03. (The lathe's
/// `SpindleDirection` states a turned thread's hand and is not this.)
pub fn ask_reverse_spindle(records: &mut Vec<Record>) {
    let said = records.iter().any(|r| matches!(r, Record::Param { name, .. } if name == "MillSpindle"));
    if said {
        return;
    }
    let at = records.iter().position(|r| matches!(r, Record::Section { begin: true })).unwrap_or(records.len());
    records.insert(at, Record::Param { name: "MillSpindle".into(), value: json!("reverse") });
}
