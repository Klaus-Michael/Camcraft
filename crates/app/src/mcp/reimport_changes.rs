//! #3915, for #3814: the `import_model` answer for an update says what
//! moved between the two revisions of the model. `changes` gives, for the
//! faces, the welded faces (patches) and the edge chains, how many ids the
//! update carried, added and lost, and `summary` is the phrase the window
//! shows after a re-import (`FeatureChanges::describe`). The diff is
//! `revision::changes`, the same one `UpdateModel::changes` gives the
//! window. An import of a new model, or a call that did not update the
//! model it names, adds nothing: the key is optional.
//!
//! #3814: every `import_model` answer, a first import or an update, also
//! carries `source`: the file the model is linked to and the SHA-256 of its
//! bytes (`ModelSource`, the record `get_job` shows). A chat that hands a
//! part over from SolidCraft reads the link from the import itself.
//!
//! #6374: an import of a STEP file also carries `modeled_threads`, the
//! count of the modeled threads that its scan found (and
//! `threads_not_checked` when the scan did not run to its end).
//!
//! Provenance: our own read-only MCP view over `geometry::revision` (this
//! repo's M3.1 design); no vendor material consulted.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::geometry::Triangle;
use crate::geometry::revision::{self, FeatureChanges, IdDiff};
use crate::model;
use crate::script::Env;
use crate::thread_callouts::{Entity, World};

/// One model's facets (shared, so no triangle is copied) and its revision
/// counter, as they stood, and how many of its threads were replaced.
type Snapshot = (Option<Arc<[Triangle]>>, u64, usize);

/// Each model's snapshot before an import: the side of the diff that an
/// update replaces.
pub(super) struct Before(HashMap<String, Snapshot>);

fn replaced(w: &World, e: &Entity) -> usize {
    crate::modeled_threads::raw(w, e).and_then(|r| r.replaced).map_or(0, |r| r.callouts.len())
}

/// Snapshot every model now. The import names its model only when it runs
/// (the given name, or the file stem), so the answer's own `model` selects
/// the entry afterwards, and the stem rule is not copied here.
pub(super) fn before(env: &Env) -> Before {
    let w = env.session.world();
    Before(
        model::named_entities(w)
            .into_iter()
            .filter(|(_, e)| model::is_model(w, e))
            .map(|(name, e)| (name, (model::facets_of(w, &e), model::rev_of(w, &e), replaced(w, &e))))
            .collect(),
    )
}

/// Add `source` to an `import_model` answer when the model it names is
/// linked to a file (a first import and an update alike), and `changes` when
/// the call updated a model that was there before it (its revision counter
/// moved). Any other answer stays as it is.
pub(super) fn add(env: &Env, before: &Before, out: &mut Value) {
    let Some(name) = out.get("model").and_then(Value::as_str).map(str::to_owned) else {
        return;
    };
    let w = env.session.world();
    let Some(e) = model::find_by_name(w, &name) else {
        return;
    };
    if let Some(s) = crate::model_source::of(w, &e) {
        out["source"] = json!({ "path": s.path, "sha256": s.sha256 });
    }
    // #6374: the modeled threads that the import of a STEP file found: a
    // count, and the reason when the scan did not run to its end (a count of
    // zero then does not mean "no threads"). Nothing was replaced.
    if let crate::modeled_threads::Read::Record { record, .. } = crate::modeled_threads::read(w, &e) {
        out["modeled_threads"] = json!(record.threads.len());
        if let Some(why) = record.not_checked() {
            out["threads_not_checked"] = json!(why);
        }
    }
    let Some((old, rev, callouts)) = before.0.get(&name) else {
        return;
    };
    if model::rev_of(w, &e) <= *rev {
        return;
    }
    let features = |tris: Option<&Arc<[Triangle]>>| match tris {
        Some(t) => model::features_of_shared(t),
        None => model::features_of_local(&[]),
    };
    let now = model::facets_of(w, &e);
    let changes = revision::changes(&features(old.as_ref()), &features(now.as_ref()));
    out["changes"] = view(&changes);
    // #6374: the new mesh has its modeled threads again.
    if *callouts > 0 && replaced(w, &e) == 0 {
        out["thread_callouts_removed"] = json!(callouts);
    }
}

/// The `changes` object: the carried, added and missing counts of each id
/// domain, and the window's one-line phrase.
fn view(ch: &FeatureChanges) -> Value {
    let counts = |d: &IdDiff| json!({ "carried": d.carried.len(), "added": d.added.len(), "missing": d.missing.len() });
    json!({
        "faces": counts(&ch.faces),
        "patches": counts(&ch.patches),
        "chains": counts(&ch.chains),
        "summary": ch.describe(),
    })
}
