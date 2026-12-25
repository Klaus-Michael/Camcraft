//! The MCP `replace_threads` and `restore_threads` tools (#6374, slice S6b):
//! put a bore at the tap-drill size in the place of a modeled thread, and put
//! the modeled thread back. Both are all or nothing and one undo step.
//!
//! Provenance: our own tool surface over `thread_callouts_cmd`; no vendor
//! material consulted.

use serde_json::{Map, Value, json};

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, req_str};
use crate::commands::CommandError;
use crate::model;
use crate::modeled_threads;
use crate::script::{Env, fnum};
use crate::thread_callouts::World;
use crate::thread_callouts_cmd::EditThreadCallouts;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "replace_threads",
        description: "Replace modeled internal threads of a STEP model with plain bores at the tap-drill size, so that a drill, a tap or a thread mill can machine the hole. This changes the model: the helical thread is gone from its geometry, and a thread callout (for example M8x1.25) says which thread the hole gets. threads is the list of ids from list_threads; all are replaced or none. Only a thread whose state is ready is replaced, at the size that list_threads gives. Refused by name: a thread that is partial, blind, cut by another feature, left-hand, of no certain standard size or of no certain profile, a thread that is replaced already, a fixture, a model with no scan record, a model that changed since its scan. The original model is kept, in the project file too: restore_threads puts a modeled thread back, and undo does too. The operations of the model go stale; detect their holes and generate them again. A tap or a thread mill that cuts another thread than the callout holds the post. The bore alone has no thread: an operation must cut it (list_threads gives cut_by). An update of the model from a file removes the callouts. One undo step.",
        schema: s_replace,
        run: replace_threads,
    },
    Tool {
        name: "restore_threads",
        description: "Put replaced threads of a model back as the modeled threads of the import. threads is the list of ids from list_threads; all are restored or none. With no replaced thread left, the model is the original again, facet by facet. When the callouts no longer match the model (list_threads says callouts_stale, and the post is held), name all of them. The operations of the model go stale. Refused by name: a thread that is not replaced. One undo step.",
        schema: s_restore,
        run: restore_threads,
    },
];

fn schema(what: &str) -> Value {
    obj(
        json!({
            "model": { "type": "string", "description": "The STEP model." },
            "threads": { "type": "array", "items": { "type": "integer", "minimum": 0 }, "minItems": 1, "description": what },
        }),
        &["model", "threads"],
    )
}

fn s_replace() -> Value {
    schema("The ids of the threads to replace, from list_threads.")
}

fn s_restore() -> Value {
    schema("The ids of the threads to put back, from list_threads.")
}

fn ids(tool: &str, a: &Map<String, Value>) -> Result<Vec<u32>, String> {
    let bad = || format!("{tool}: \"threads\" must be a list of thread ids from list_threads");
    let list = a.get("threads").and_then(Value::as_array).ok_or_else(bad)?;
    list.iter().map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(bad)).collect()
}

fn replace_threads(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    run(env, a, "replace_threads", "replaced", EditThreadCallouts::replace)
}

fn restore_threads(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    run(env, a, "restore_threads", "restored", EditThreadCallouts::restore)
}

type Edit = fn(&World, &str, &[u32]) -> Result<EditThreadCallouts, CommandError>;

fn run(env: &mut Env, a: &Map<String, Value>, tool: &str, done: &str, edit: Edit) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let ids = ids(tool, a)?;
    let cmd = edit(env.session.world(), name, &ids).map_err(cmd_err)?;
    let changed: Vec<Value> = cmd.changed().iter().map(|c| json!({ "id": c.id, "thread": c.label(), "tap_drill_mm": fnum(c.tap_drill_mm) })).collect();
    let (world, history) = env.session.parts();
    cmd.run(history, world);
    let entity = model::find_by_name(env.session.world(), name).ok_or_else(|| format!("{tool}: no model named {name:?}"))?;
    let mut out = super::thread_tools::readout(env.session.world(), name, &modeled_threads::read(env.session.world(), &entity));
    out[done] = Value::Array(changed);
    out["note"] = json!(if done == "replaced" {
        "The model changed: each named thread is now a plain bore at its tap-drill size. An operation must cut the thread. Detect the holes of its operations and generate them again."
    } else {
        "The model changed: each named thread is a modeled thread again. Generate the operations of the model again."
    });
    Ok(out)
}
