//! `set_operation_suppressed` (#6133): suppress an operation, or bring
//! it back, through `EditOperationParams::with_suppressed` - the
//! undoable command the GUI's right-click Suppress / Unsuppress row runs
//! (#110). One undo step. A suppressed operation keeps its toolpath and
//! stays in the document; the program (`active_program`, #5855) leaves
//! it out, so `verify` and `post` skip it as they do for the GUI's.
//!
//! Provenance: our own JSON surface over CamCraft's suppression command;
//! no vendor material consulted.

use super::edit::find_op;
use super::program_entry_tools::apply_edit;
use super::tools::{req_str, Tool};
use crate::commands::EditOperationParams;
use crate::model;
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_operation_suppressed",
    description: "Suppress an operation (\"suppressed\": true) or bring it back (false), as the operation's right-click Suppress / Unsuppress does. A suppressed operation stays in the document with its toolpath, but it is not in the program: verify lists it under not_in_program and post leaves it out. get_job shows \"suppressed\" on each operation. One undo step; asking for the state it already has changes nothing, adds no undo step and answers \"changed\": false. Refused by name: an unknown operation.",
    schema: s_set_suppressed,
    run: set_operation_suppressed,
}];

fn set_operation_suppressed(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let suppressed = match a.get("suppressed") {
        Some(Value::Bool(b)) => *b,
        None | Some(Value::Null) => return Err("\"suppressed\" is required".into()),
        Some(other) => return Err(format!("\"suppressed\" must be true or false, got {other}")),
    };
    let now = model::find_by_name(env.session.world(), &key)
        .and_then(|e| model::operation_of(env.session.world(), &e))
        .is_some_and(|o| o.suppressed);
    // The state it already has: no command, so no empty undo step.
    if now == suppressed {
        return Ok(json!({ "operation": key, "suppressed": suppressed, "changed": false }));
    }
    let cmd = EditOperationParams::with_suppressed(env.session.world(), &key, suppressed).map_err(|e| e.to_string())?;
    // The operation-edit door the other op tools share: one undo step,
    // and no new history call site (the boundary ratchet, #6886).
    apply_edit(env, Some(cmd), &key, None)?;
    Ok(json!({ "operation": key, "suppressed": suppressed, "changed": true }))
}

fn s_set_suppressed() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Operation name (key or label)." },
            "suppressed": { "type": "boolean", "description": "true leaves the operation out of the program; false puts it back." }
        },
        "required": ["name", "suppressed"],
        "additionalProperties": false
    })
}
