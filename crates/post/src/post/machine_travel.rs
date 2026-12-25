//! The linear axes' stated travel (#1882) as the script's
//! `machine.travel`: `{ X: [min, max] | null, Y: ..., Z: ... }` in mm,
//! beside the rotary travel that `machine.rotaries[i].travel` carries,
//! and their stated feed limits (#8076) as `machine.linearFeeds`.
//!
//! Provenance: our own script contract (`assets/posts/AGENTS.md`). The
//! numbers are the machine file's stated strokes, never a guess: an
//! axis that states none is `null`.

use crate::machine::parse_mch;
use serde_json::{json, Map, Value};

const LETTERS: [&str; 3] = ["X", "Y", "Z"];

fn pair(v: Option<&Value>) -> Value {
    let Some(a) = v.and_then(Value::as_array) else { return Value::Null };
    match (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) {
        (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() && lo <= hi => json!([lo, hi]),
        _ => Value::Null,
    }
}

/// The linear travel through either door: the mirror's static axes
/// (`kinematics.static.axes[i].travel`), or a raw vendor tree read by
/// the same parser the app mounts with.
#[must_use]
pub fn linear(m: &Value) -> Value {
    let mut out = Map::new();
    for l in LETTERS {
        out.insert(l.to_owned(), Value::Null);
    }
    if let Some(axes) = m.pointer("/kinematics/static/axes").and_then(Value::as_array) {
        for a in axes {
            if let Some(l) = a.get("letter").and_then(Value::as_str).filter(|l| LETTERS.contains(l)) {
                out.insert(l.to_owned(), pair(a.get("travel")));
            }
        }
    } else if m.pointer("/kinematics/default/parts").is_some()
        && let Ok(parsed) = parse_mch(&m.to_string())
    {
        for a in parsed.axes.iter().filter(|a| !a.rotary && LETTERS.contains(&a.name.as_str())) {
            if let Some((lo, hi)) = a.travel {
                out.insert(a.name.clone(), pair(Some(&json!([lo, hi]))));
            }
        }
    }
    Value::Object(out)
}

/// The highest feed that each linear axis states (`max_normal_speed`), as
/// `machine.linearFeeds`: `{ X: mm/min | null, Y: ..., Z: ... }` (#8076).
/// `machine.feedRateMax` is the fastest of them only. Read through the
/// same two doors as [`linear`].
#[must_use]
pub fn linear_feeds(m: &Value) -> Value {
    let raw = (m.pointer("/kinematics/static/axes").is_none() && m.pointer("/kinematics/default/parts").is_some())
        .then(|| parse_mch(&m.to_string()).ok())
        .flatten();
    let stated = |l: &str| match &raw {
        Some(parsed) => parsed.axes.iter().find(|a| !a.rotary && a.name == l).and_then(|a| a.feed),
        None => {
            let axes = m.pointer("/kinematics/static/axes").and_then(Value::as_array)?;
            axes.iter().find(|a| a.get("letter").and_then(Value::as_str) == Some(l))?.pointer("/speeds/normal")?.as_f64()
        }
    };
    let feeds = LETTERS.map(|l| (l.to_owned(), json!(stated(l).filter(|f| f.is_finite() && *f > 0.0))));
    Value::Object(feeds.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both doors read each axis's own `max_normal_speed`; an unstated one is null.
    #[test]
    fn linear_feeds_state_each_axis_and_never_the_fastest_for_all() {
        let text = include_str!("../../../../assets/machines/grbl-4axis.mch");
        let want = json!({ "X": 4000.0, "Y": 4000.0, "Z": 1500.0 });
        let raw: Value = serde_json::from_str(text).expect("JSON");
        let mirrored = |t: &str| super::super::machine::mirror(&parse_mch(t).expect("a machine"));
        assert_eq!(linear_feeds(&raw), want);
        assert_eq!(linear_feeds(&mirrored(text)), want);
        let unstated = text.replace(r#""Z": { "coordinate": 2, "max_normal_speed": 1500.0,"#, r#""Z": { "coordinate": 2,"#);
        assert_eq!(linear_feeds(&mirrored(&unstated)), json!({ "X": 4000.0, "Y": 4000.0, "Z": null }));
        assert_eq!(linear_feeds(&json!({})), json!({ "X": null, "Y": null, "Z": null }));
    }
}
