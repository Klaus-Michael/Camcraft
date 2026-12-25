//! The modeled-thread note on an operation row of `generate` and `verify`
//! (#6374, slice S4, the owner's rule: a tap or thread-mill check that is
//! flagged by the modeled crests shows the named state "modeled thread, not
//! replaced yet"). The note is added to the row. It changes no status, no
//! warning count, no blocking flag and no finding: the verdict is the
//! generator's and the check's own. It states one fact about a hole and
//! gives no cause for any finding: the same note stands on a clean row.
//!
//! Provenance: our own readout over `thread_holes`; no vendor material consulted.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::operation::{OpParams, SrcRef};
use crate::script::Env;
use crate::thread_holes::{Named, held_by, named};
use crate::{drilling::Hole, model};

/// The axial holes that an operation drills, bores or threads, with the model
/// that they were found on. The `cross` list of a Drill operation (radial
/// holes) is not read: the thread match is made on upright axes along Z, and
/// no radial model is pinned, so such a hole gets no note (the tool
/// descriptions say so).
fn holes_and_model<'a>(params: &'a OpParams, src: &'a SrcRef) -> Option<(&'a [Hole], &'a str)> {
    let SrcRef::Entity(model_name) = src else { return None };
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => Some((holes, model_name)),
        _ => None,
    }
}

/// The threads of each (model, setup) pair that a call has read: each pair is
/// projected once per call, not once per row.
type Seen = HashMap<(String, Option<String>), Named>;

/// The notes of operation `key`, or `None` when it has nothing to say.
fn notes_of(env: &Env, key: &str, seen: &mut Seen) -> Option<Vec<Value>> {
    let e = model::find_by_name(env.session.world(), key)?;
    let op = model::operation_of(env.session.world(), &e)?;
    let (holes, model_name) = holes_and_model(&op.params, &op.src)?;
    let entity = model::find_by_name(env.session.world(), model_name)?;
    let view = seen.entry((model_name.to_owned(), op.setup.clone())).or_insert_with(|| named(env.session.world(), &entity, op.setup.as_deref()));
    match &*view {
        Named::NotApplicable => None,
        Named::NotChecked(why) => Some(vec![json!({ "threads_checked": "not_checked", "note": why })]),
        Named::Checked { threads } => {
            let mut out = Vec::new();
            for (i, hole) in holes.iter().enumerate() {
                for id in held_by(threads, hole) {
                    let Some(t) = threads.iter().find(|t| t.id == id) else { continue };
                    out.push(json!({
                        "hole": i + 1,
                        "thread": t.label,
                        "thread_id": t.id,
                        "replaced": t.replaced,
                        "note": if t.replaced {
                            format!("this hole is the tap-drill bore of thread {}, which replaced the modeled thread", t.label)
                        } else {
                            format!("this hole holds modeled thread {}, not replaced yet", t.label)
                        },
                    }));
                }
            }
            (!out.is_empty()).then_some(out)
        }
    }
}

fn annotate_with(env: &Env, row: &mut Value, seen: &mut Seen) {
    let Some(key) = row["key"].as_str().map(str::to_owned) else { return };
    if let Some(notes) = notes_of(env, &key, seen) {
        row["modeled_thread_notes"] = Value::Array(notes);
    }
}

/// Add `modeled_thread_notes` to one row (it has a `key`) that has a note.
/// The row and its notes come from one read of one world, so a caller never
/// gets the verdict of one operation with the notes of another.
pub(super) fn annotate_row(env: &Env, row: &mut Value) {
    annotate_with(env, row, &mut Seen::new());
}

/// [`annotate_row`] for each row of an array; the threads of a model are
/// projected once for the whole call.
pub(super) fn annotate(env: &Env, rows: &mut Value) {
    let mut seen = Seen::new();
    for row in rows.as_array_mut().into_iter().flatten() {
        annotate_with(env, row, &mut seen);
    }
}
