//! The wire forms that the stdio server's background lane takes (#3035, #6837): a `generate` call,
//! the id of a tool call, and `notifications/cancelled`; the cancellation form is the public MCP
//! specification's (revision 2025-06-18).

use serde_json::{json, Map, Value};

/// What a background `generate` runs.
pub(super) enum Call {
    /// The named operations, or with none every operation that is not current.
    Names(Vec<Value>),
    /// #6837: the whole program, through `ProgramBatch`.
    Program,
}

/// `{"all": true}`, alone or with a null `name`. Each other form with
/// `all` goes to the synchronous handler, which answers or refuses it.
fn wants_program(msg: &Value) -> bool {
    let Some(Value::Object(a)) = msg.get("params").and_then(|p| p.get("arguments")) else {
        return false;
    };
    let only_all = |a: &Map<String, Value>| a.iter().all(|(k, v)| k == "all" || (k == "name" && v.is_null()));
    a.get("all") == Some(&Value::Bool(true)) && only_all(a)
}

/// The arguments without an `all` that is `false` or `null`.
fn without_plain_all(args: &Value) -> Value {
    match args {
        Value::Object(a) if matches!(a.get("all"), Some(Value::Bool(false) | Value::Null)) => {
            let mut a = a.clone();
            a.remove("all");
            Value::Object(a)
        }
        other => other.clone(),
    }
}

/// A `tools/call` of `generate` that the background lane takes: a request
/// with an id and no argument but an optional non-empty `name`, or
/// #6837 `all: true` (with at most a null `name`). Each other
/// form goes to the synchronous handler, which answers or refuses it.
pub(super) fn generate_call(msg: &Value) -> Option<(Value, Call)> {
    let id = tool_call_id(msg, "generate")?;
    if wants_program(msg) {
        return Some((id, Call::Program));
    }
    // #6837: `all: false` or `all: null` is the generate of before `all`.
    let args = msg.get("params").and_then(|p| p.get("arguments")).map(without_plain_all);
    let names = match args.as_ref() {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Object(a)) if a.is_empty() => Vec::new(),
        Some(Value::Object(a)) if a.len() == 1 => match a.get("name") {
            Some(Value::Null) => Vec::new(),
            Some(Value::String(n)) if !n.is_empty() => vec![json!(n)],
            _ => return None,
        },
        Some(_) => return None,
    };
    Some((id, Call::Names(names)))
}

/// The id of a well-formed `tools/call` request of tool `name`.
pub(super) fn tool_call_id(msg: &Value, name: &str) -> Option<Value> {
    let id = msg.get("id")?;
    // Match the synchronous handler: every non-null id gets an answer.
    let id_ok = !id.is_null();
    let call = msg.get("jsonrpc") == Some(&json!("2.0"))
        && msg.get("method").and_then(Value::as_str) == Some("tools/call")
        && msg.get("params").and_then(|p| p.get("name")).and_then(Value::as_str) == Some(name);
    (id_ok && call).then(|| id.clone())
}

/// The `requestId` of a `notifications/cancelled` notification.
pub(super) fn cancelled_request(msg: &Value) -> Option<Value> {
    let note = msg.get("id").is_none() && msg.get("method").and_then(Value::as_str) == Some("notifications/cancelled");
    note.then(|| msg.get("params").and_then(|p| p.get("requestId")).cloned()).flatten()
}
