//! The MCP blank document (#6880): `new_document` replaces the session's
//! document with the app's one blank (`world::blank_document`), the same
//! function the window's File > New calls, and clears undo history the way
//! `open_project` does.
//!
//! Provenance: our own tool surface over this repo's world construction.

use super::tools::Tool;
use crate::script::Env;

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "new_document",
        description: "Start a new blank document, replacing the current one and clearing undo history, like open_project: no models, setups, tools or operations; millimetres; no machine; the built-in post; default post options and program info; no component table, work offset, material or ribbon pins. Unsaved changes are not kept: save_project first to keep them. The session then has no file: save_project needs a path.",
        schema: s_new_document,
        run: new_document,
    },
    Tool {
        name: "list_documents",
        description: "List the live window's open project documents and the active document id. Other tools address the active tab; a GUI tab switch is not communicated to the agent.",
        schema: s_documents,
        run: live_only,
    },
    Tool {
        name: "activate_document",
        description: "Activate one open project document in the live CamCraft window. A running post refuses the switch; parked work waits until its tab is active again.",
        schema: s_document_id,
        run: live_only,
    },
    Tool {
        name: "close_document",
        description: "Close one open project document in the live CamCraft window. A dirty document stays open and raises the same Save/Don't Save/Cancel question as its tab.",
        schema: s_document_id,
        run: live_only,
    },
];

fn s_new_document() -> Value {
    json!({ "type": "object", "properties": {}, "required": [], "additionalProperties": false })
}

fn s_documents() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

fn s_document_id() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "integer", "minimum": 1, "description": "A document id from list_documents." }
        },
        "required": ["id"],
        "additionalProperties": false
    })
}

fn live_only(_env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    Err(String::from("document tools require a live CamCraft window; use camcraft-cli --ui"))
}

pub(super) fn output_schema(name: &str) -> Option<Value> {
    let document = json!({
        "type": "object",
        "properties": {
            "id": { "type": "integer" },
            "name": { "type": "string" },
            "path": { "type": ["string", "null"] },
            "dirty": { "type": "boolean" },
            "read_only": { "type": "boolean" },
            "active": { "type": "boolean" }
        },
        "required": ["id", "name", "path", "dirty", "read_only", "active"],
        "additionalProperties": false
    });
    match name {
        "list_documents" => Some(json!({
            "type": "object",
            "properties": {
                "documents": { "type": "array", "items": document },
                "active": { "type": "integer" }
            },
            "required": ["documents", "active"],
            "additionalProperties": false
        })),
        "activate_document" => Some(json!({
            "type": "object",
            "properties": { "active": document },
            "required": ["active"],
            "additionalProperties": false
        })),
        "close_document" => Some(json!({
            "type": "object",
            "properties": {
                "closed": { "type": "boolean" },
                "needs_user": { "type": "boolean" },
                "active": { "type": "integer" }
            },
            "required": ["closed", "needs_user", "active"],
            "additionalProperties": false
        })),
        _ => None,
    }
}

fn new_document(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    env.session.replace(crate::world::blank_document(), None, None);
    // #6629: the old world and history are gone; no kept answer names their meshes.
    crate::world::forget_closed_document();
    env.posted = None;
    env.doc_read_only = false;
    Ok(json!({ "new_document": true, "operations": [] }))
}
