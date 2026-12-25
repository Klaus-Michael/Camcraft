//! The JSON-RPC 2.0 envelope of the MCP server (#128): the reserved
//! error codes, the `initialize` answer, and the shapes of a tool answer,
//! a tool error and a protocol error.
//!
//! Provenance: JSON-RPC 2.0 (jsonrpc.org/specification) and the public MCP
//! specification (modelcontextprotocol.io, revision 2025-06-18). Our own
//! code over serde_json; no MCP SDK. Clean-room, public sources only.

use super::{render, PROTOCOL_VERSIONS};

use serde_json::{json, Value};

// JSON-RPC 2.0's reserved error codes.
pub(super) const PARSE_ERROR: i64 = -32700;
pub(super) const INVALID_REQUEST: i64 = -32600;
pub(super) const METHOD_NOT_FOUND: i64 = -32601;
pub(super) const INVALID_PARAMS: i64 = -32602;

pub(super) fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .and_then(|a| PROTOCOL_VERSIONS.iter().find(|v| **v == a))
        .copied()
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "camcraft", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "CamCraft headless CAM document. Typical flow: import_model, set_stock, \
add_tool, add_operation, generate, verify, post. Every change is undoable (undo / redo); \
get_job shows the whole document; list_operation_types shows each kind's parameters.",
    })
}

/// A tool answer: the JSON as text (every client reads that) and as
/// `structuredContent` (clients that read data take it from there).
/// A picture (#182) rides the answer under `render::PNG_KEY` and is
/// lifted out into an image content block after the text, so the JSON
/// copies never carry the base64 twice.
pub(super) fn tool_ok(value: Value) -> Value {
    let mut structured = match value {
        Value::Object(_) => value,
        other => json!({ "result": other }),
    };
    let png = structured.as_object_mut().and_then(|m| m.remove(render::PNG_KEY));
    let text = serde_json::to_string_pretty(&structured).unwrap_or_default();
    let mut content = vec![json!({ "type": "text", "text": text })];
    if let Some(Value::String(data)) = png {
        content.push(json!({ "type": "image", "data": data, "mimeType": "image/png" }));
    }
    json!({
        "content": content,
        "structuredContent": structured,
        "isError": false,
    })
}

pub(super) fn tool_err(msg: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
}

/// #5859: the data of a refusal that has findings: the text of the refusal
/// and its findings, in verify's shape. `None` when it has only its text.
pub(crate) fn refusal_json(reason: &str, findings: &[Value]) -> Option<Value> {
    (!findings.is_empty()).then(|| json!({ "reason": reason, "findings": findings }))
}

/// [`tool_err`], with the findings of a refused post as `structuredContent`
/// next to the unchanged text (MCP allows both on an error result).
pub(super) fn tool_refused(msg: &str, findings: &[Value]) -> Value {
    let mut out = tool_err(msg);
    if let Some(data) = refusal_json(msg, findings) {
        out["structuredContent"] = data;
    }
    out
}

pub(super) fn rpc_error(id: Value, code: i64, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
}

pub(super) fn parse_error(msg: &str) -> String {
    rpc_error(Value::Null, PARSE_ERROR, &format!("parse error: {msg}")).to_string()
}
