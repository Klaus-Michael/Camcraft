//! The `default_coolant` key of a `.mch` machine file (#3124): the coolant
//! new operations start on, read beside the tool station's coolant list.
//!
//! Provenance: split out of `parse_parts` along the default-coolant seam;
//! our own machine-file grammar and the posts' coolant resolution.

use super::def::Coolant;
use super::parse_parts::{find_type, parse_coolants};
use crate::post::CoolantMode;

/// The `default_coolant` a file states (#3124), with the key it was read
/// from (`tool_station.default_coolant`, or `tooling.default_coolant`
/// beside a list kept at the tooling root). Unstated or null reads
/// `None`. A value that is not a string, a word that names no coolant
/// mode, or a mode the coded list cannot post is refused as
/// `(key, rule)`: a new op never starts on a coolant its own post would
/// refuse.
pub(super) fn stated_default_coolant(
    v: &serde_json::Value,
    parts: &serde_json::Value,
    coolants: &[Coolant],
) -> Result<Option<CoolantMode>, (String, String)> {
    let station = find_type(parts, "head")
        .and_then(|h| h.get("tool_station"))
        .and_then(|t| t.get("default_coolant"))
        .filter(|w| !w.is_null());
    let (key, word) = match station {
        Some(w) => ("tool_station.default_coolant", w),
        None => match v.pointer("/tooling/default_coolant") {
            None | Some(serde_json::Value::Null) => return Ok(None),
            Some(w) => ("tooling.default_coolant", w),
        },
    };
    let refuse = |rule: String| Err((key.to_owned(), rule));
    let Some(word) = word.as_str() else {
        return refuse(format!("must be a coolant name such as \"Off\" or \"Flood\", not {word}"));
    };
    let Some(mode) = CoolantMode::of_default_word(word) else {
        return refuse(format!("\"{word}\" is not Off, Flood, Mist, Air or Through-tool"));
    };
    if let Some(rule) = mode.uncoded_rule(coolants) {
        return refuse(rule);
    }
    Ok(Some(mode))
}

/// The `default_coolant` refusal of a raw `.mch` (#3124), as
/// `(key, rule)`, for the machine editor's validator: the same reading
/// as the reader's, so the pane names the key instead of a bare file
/// refusal.
#[must_use]
pub fn default_coolant_refusal(v: &serde_json::Value) -> Option<(String, String)> {
    let parts = v.pointer("/kinematics/default/parts")?;
    let mut coolants = parse_coolants(
        find_type(parts, "head")
            .and_then(|h| h.get("tool_station"))
            .and_then(|t| t.get("coolants")),
    );
    if coolants.is_empty() {
        coolants = parse_coolants(v.pointer("/tooling/coolants"));
    }
    stated_default_coolant(v, parts, &coolants).err()
}
