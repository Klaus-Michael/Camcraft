//! The modeled threads in the answer of `detect_holes` (#6374, slice S4):
//! each hole that holds a modeled thread of the model carries its name and
//! state, and a `threads` list names every thread of the model, with the
//! holes that hold it. It only names. No hole leaves its group, no group
//! changes, nothing is replaced, so a tap or a thread mill stays possible
//! on the hole. A model whose threads were not checked says so: it never
//! reads as "no threads".
//!
//! Provenance: our own readout over `thread_holes`; no vendor material consulted.

use serde_json::{Value, json};

use crate::drilling::HoleGroup;
use crate::script::fnum;
use crate::thread_holes::{Named, ThreadAt, held_by};

fn tag(t: &ThreadAt) -> Value {
    json!({
        "id": t.id,
        "label": t.label,
        "state": t.state,
        "cause": t.cause,
        "replaced": t.replaced,
        "note": if t.replaced {
            format!("thread {}: this hole is its tap-drill bore. An operation must cut the thread.", t.label)
        } else {
            format!("modeled thread {}, not replaced yet. The hole stays in its group. A tap or thread-mill check can flag the modeled crests until the thread is replaced.", t.label)
        },
    })
}

/// Add `modeled_thread` to each hole row of `rows` (one row per group, as
/// `group_view` made them) whose hole holds a thread, and give the
/// answer's `threads`, `threads_checked` and, when it applies, the reason.
pub(super) fn add(out: &mut Value, rows: &mut [Value], groups: &[HoleGroup], named: &Named) {
    let (checked, reason, list) = match named {
        Named::NotApplicable => ("not_applicable", Some("the model has no STEP text: only a STEP import is scanned for modeled threads".to_owned()), None),
        Named::NotChecked(why) => ("not_checked", Some(why.clone()), None),
        Named::Checked { threads } => ("complete", None, Some(threads)),
    };
    out["threads_checked"] = json!(checked);
    if let Some(why) = reason {
        out["threads_reason"] = json!(why);
    }
    let Some(threads) = list else {
        out["threads"] = json!([]);
        return;
    };
    let mut held: Vec<Vec<Value>> = vec![Vec::new(); threads.len()];
    for (gi, g) in groups.iter().enumerate() {
        for (hi, h) in g.holes.iter().enumerate() {
            let ids = held_by(threads, h);
            let Some(cell) = rows.get_mut(gi).and_then(|r| r.get_mut("holes")).and_then(|hs| hs.get_mut(hi)) else {
                continue;
            };
            let tags: Vec<Value> = threads.iter().filter(|t| ids.contains(&t.id)).map(tag).collect();
            for (i, t) in threads.iter().enumerate() {
                if ids.contains(&t.id) {
                    held[i].push(json!({ "group": gi, "hole": hi }));
                }
            }
            if !tags.is_empty() {
                cell["modeled_thread"] = tags[0].clone();
                if tags.len() > 1 {
                    cell["modeled_threads"] = Value::Array(tags);
                }
            }
        }
    }
    out["threads"] = Value::Array(
        threads
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let holes = held[i].clone();
                let note = if t.replaced {
                    format!("thread {}: replaced with a bore at its tap-drill size", t.label)
                } else if holes.is_empty() {
                    format!("modeled thread {}, not replaced: no axial hole of this model sits on its axis", t.label)
                } else {
                    format!("modeled thread {}, not replaced: the hole stays in its group", t.label)
                };
                json!({
                    "id": t.id, "label": t.label, "state": t.state, "cause": t.cause, "replaced": t.replaced,
                    "major_mm": fnum(t.major_mm), "minor_mm": fnum(t.minor_mm),
                    "xy": t.xy.map(|p| [fnum(p[0]), fnum(p[1])]),
                    "holes": holes, "note": note,
                })
            })
            .collect(),
    );
}
