//! One verifier warning as MCP data (#3324, #6030).
//! Provenance: our own names for the verify findings, read as JSON.

use crate::verify::{kind_and_move, Warning};
use serde_json::{json, Value};

/// One verifier warning as data. The kind names are
/// [`kind_and_move`]'s, which the post warnings carry too (#5859).
pub(in crate::mcp) fn finding(op: &str, w: &Warning) -> Value {
    let (kind, at) = kind_and_move(w);
    json!({
        "op": op,
        "move": at,
        "kind": kind,
        "message": w.to_string(),
        "blocks_post": w.blocks_post(),
    })
}

