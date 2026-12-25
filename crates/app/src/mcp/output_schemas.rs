//! The MCP `outputSchema` of each tool whose `structuredContent` has a
//! fixed shape (#4445), so a client knows the answer before the call.
//! A tool not named here answers a shape that depends on its arguments
//! or on the document, and lists no output schema.
//!
//! Provenance: MCP specification 2025-06-18 (tools, outputSchema); JSON
//! Schema vocabulary (json-schema.org); the shapes are our own handlers'.

use super::tools::Tool;
use serde_json::{json, Value};

/// One `tools/list` row: name, description, input schema and, for a tool
/// with a fixed answer, its output schema.
pub(super) fn row(t: &Tool) -> Value {
    let mut row = json!({ "name": t.name, "description": t.description, "inputSchema": (t.schema)() });
    if let Some(out) = of(t.name) {
        row["outputSchema"] = out;
    }
    row
}

/// The output schema of the tool `name`, or `None` when its answer has no
/// fixed shape. Each schema describes what the handler returns (pinned by
/// `crates/app/tests/mcp/schemas.rs`).
pub(super) fn of(name: &str) -> Option<Value> {
    match name {
        "undo" => Some(history("undone", "true: the last change is taken back.")),
        "redo" => Some(history("redone", "true: the last undone change is made again.")),
        "get_selection" => Some(selection()),
        _ => super::document_tools::output_schema(name),
    }
}

/// `undo` and `redo` (`edit::history_state` plus the flag of the step).
fn history(flag: &str, flag_text: &str) -> Value {
    json!({
        "type": "object",
        "properties": {
            "can_undo": { "type": "boolean", "description": "A change is left to undo." },
            "can_redo": { "type": "boolean", "description": "An undone change is left to redo." },
            flag: { "type": "boolean", "description": flag_text },
        },
        "required": ["can_undo", "can_redo", flag],
        "additionalProperties": false,
    })
}

/// `get_selection` (`selection::get_selection`).
fn selection() -> Value {
    let name_or_null = |text: &str| json!({ "type": ["string", "null"], "description": text });
    json!({
        "type": "object",
        "properties": {
            "selected_entities": {
                "type": "array",
                "items": { "type": "string" },
                "description": "The names of the selected entities.",
            },
            "active_setup": name_or_null("The name of the active setup."),
            "selected_operation": name_or_null("The name of the selected operation."),
            "pick_mode": {
                "type": ["string", "null"],
                "enum": ["model", "face", "edge", "vertex", null],
                "description": "The viewport pick mode of a live session; null when headless.",
            },
            "geometry_picks": {
                "type": "array",
                "items": { "type": "object" },
                "description": "The active geometry picks of a live session.",
            },
        },
        "required": ["selected_entities", "active_setup", "selected_operation", "pick_mode", "geometry_picks"],
        "additionalProperties": false,
    })
}
