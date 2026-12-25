//! #6133: `set_operation_suppressed` suppresses and unsuppresses an
//! operation over MCP with the GUI's command (#110): one undo step,
//! shown in `get_job`, left out of `verify`'s program and the post, the
//! state it already has a no-op with no undo step, and refusals by name.
//! Provenance: our own MCP contract over `EditOperationParams::with_suppressed`.
//!
//! Gate map: covers app::mcp::op_suppress_tools, app::mcp::job (get_job), app::active_program.

use super::super::{tmp_dir, Client};
use serde_json::{json, Value};

fn suppressed(c: &mut Client, key: &str) -> Value {
    let job = c.ok("get_job", json!({}));
    job["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["key"] == json!(key)))
        .map(|o| o["suppressed"].clone())
        .unwrap_or(Value::Null)
}

fn post(c: &mut Client, nc: &std::path::Path) -> String {
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    std::fs::read_to_string(nc).expect("nc")
}

#[test]
fn an_operation_is_suppressed_and_back_over_mcp_with_undo() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Face1" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Face2" }));
    c.ok("generate", json!({}));
    assert_eq!(suppressed(&mut c, "Face2"), json!(false), "get_job says suppressed: false by default");

    let r = c.ok("set_operation_suppressed", json!({ "name": "Face2", "suppressed": true }));
    assert_eq!(r, json!({ "operation": "Face2", "suppressed": true, "changed": true }));
    assert_eq!(suppressed(&mut c, "Face2"), json!(true));

    // The program leaves it out: verify names it, the post skips it.
    let v = c.ok("verify", json!({}));
    assert_eq!(v["not_in_program"], json!(["Face2"]), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
    let dir = tmp_dir("op_suppress");
    let nc = dir.join("out.nc");
    let g = post(&mut c, &nc);
    assert!(g.contains("Face1") && !g.contains("Face2"), "the suppressed op is not posted:\n{g}");

    // The state it already has: changed false, and no undo step.
    let same = c.ok("set_operation_suppressed", json!({ "name": "Face2", "suppressed": true }));
    assert_eq!(same["changed"], json!(false), "{same}");

    // One undo puts it back in the program; redo takes it out again.
    c.ok("undo", json!({}));
    assert_eq!(suppressed(&mut c, "Face2"), json!(false), "one undo step");
    assert_eq!(c.ok("verify", json!({}))["not_in_program"], json!([]));
    c.ok("redo", json!({}));
    assert_eq!(suppressed(&mut c, "Face2"), json!(true));

    // Unsuppress: back in the post.
    let back = c.ok("set_operation_suppressed", json!({ "name": "Face2", "suppressed": false }));
    assert_eq!(back["changed"], json!(true), "{back}");
    let g = post(&mut c, &nc);
    assert!(g.contains("Face1") && g.contains("Face2"), "unsuppressed op posts again:\n{g}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_operation_suppressed_refuses_by_name_and_changes_nothing() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Face1" }));
    let m = c.refused("set_operation_suppressed", json!({ "name": "Nope", "suppressed": true }));
    assert!(m.contains("no operation named 'Nope'"), "{m}");
    let m = c.refused("set_operation_suppressed", json!({ "name": "Face1", "suppressed": "yes" }));
    assert!(m.contains("suppressed"), "{m}");
    let m = c.refused("set_operation_suppressed", json!({ "name": "Face1" }));
    assert!(m.contains("suppressed"), "{m}");
    assert_eq!(suppressed(&mut c, "Face1"), json!(false), "nothing changed");
    // The last undo step is still the add, not a suppression.
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["operations"].as_array().map(Vec::len), Some(0));
}
