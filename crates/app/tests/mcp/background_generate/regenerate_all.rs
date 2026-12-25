//! #6837: `generate {"all": true}` on the background lane - every
//! operation of the program is regenerated, one round per worker, and
//! lands as one undo step; a cancel or a document change writes nothing.
//!
//! Provenance: our own tests over our own server and the RegenerateProgram
//! command (#6827).
//!
//! Gate map: covers app::mcp (background::program, background::wire),
//! app::mcp::tools (generate), app::commands (regenerate_program).

use super::Session;
use serde_json::{json, Value};

fn three_faces() -> Session {
    let s = Session::start();
    s.ok(1, "set_stock", json!({ "box": { "dx": 20.0, "dy": 20.0, "dz": 10.0 } }));
    s.ok(2, "add_tool", json!({ "catalog": "EM-0400-2FL" }));
    for (id, name) in [(3, "First"), (4, "Second"), (5, "Third")] {
        s.ok(id, "add_operation", json!({ "kind": "Face", "name": name, "tool": "EM-0400-2FL" }));
    }
    for (id, name) in [(6, "First"), (7, "Second"), (8, "Third")] {
        s.call(id, "generate", json!({ "name": name }));
        s.release();
        assert_eq!(s.next()["id"], json!(id));
    }
    s
}

fn statuses(s: &Session, id: i64) -> Vec<String> {
    s.ok(id, "get_job", json!({}))["operations"]
        .as_array().expect("operations")
        .iter().map(|op| op["status"].as_str().expect("status").to_owned()).collect()
}

fn keys(result: &Value) -> Vec<String> {
    result["structuredContent"]["generated"].as_array().expect("generated")
        .iter().map(|op| op["key"].as_str().expect("key").to_owned()).collect()
}

fn error_text(reply: &Value) -> String {
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    reply["result"]["content"][0]["text"].as_str().expect("text").to_owned()
}

#[test]
fn background_generate_all_runs_on_the_worker_and_is_one_undo_step() {
    let s = three_faces();
    s.call(10, "generate", json!({ "all": true }));
    // `ok` asserts the next line answers 11: no answer for 10 came first.
    assert_eq!(statuses(&s, 11), ["ok", "ok", "ok"]);
    s.call(12, "generate", json!({}));
    let busy = s.next();
    assert_eq!(busy["id"], json!(12), "{busy}");
    assert!(error_text(&busy).contains("another generate is running"), "{busy}");
    s.release();
    s.release();
    assert_eq!(statuses(&s, 13), ["ok", "ok", "ok"]);
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    assert_eq!(done["result"]["isError"], json!(false), "{done}");
    assert_eq!(keys(&done["result"]), ["First", "Second", "Third"], "{done}");
    s.ok(14, "undo", json!({}));
    assert_eq!(statuses(&s, 15), ["ok", "ok", "ok"], "one undo restores every earlier path");
    s.ok(16, "undo", json!({}));
    assert_eq!(statuses(&s, 17), ["ok", "ok", "never"], "the step before was Third's own generation");
    s.finish();
}

#[test]
fn background_generate_all_cancel_leaves_the_document_as_it_was() {
    let s = three_faces();
    let before = s.ok(9, "get_job", json!({}));
    s.call(10, "generate", json!({ "all": true }));
    s.release();
    assert_eq!(statuses(&s, 11), ["ok", "ok", "ok"]);
    s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 10 } }));
    assert_eq!(s.ok(12, "get_job", json!({})), before, "a cancel leaves the document as it was");
    s.ok(13, "undo", json!({}));
    assert_eq!(statuses(&s, 14), ["ok", "ok", "never"], "the undo took Third's own generation, not a regenerate");
    s.release();
    let rest = s.finish();
    assert!(rest.iter().all(|r| r["id"] != json!(10)), "a cancelled request gets no answer: {rest:?}");
}

#[test]
fn background_generate_all_is_discarded_when_the_document_changes() {
    let s = three_faces();
    s.call(10, "generate", json!({ "all": true }));
    s.release();
    assert_eq!(statuses(&s, 11), ["ok", "ok", "ok"]);
    s.ok(12, "edit_operation", json!({ "name": "First", "params": { "stepover": 2.0 } }));
    // One more release only: the batch must answer without a third round.
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    let text = error_text(&done);
    assert!(text.contains("discarded") && text.contains("nothing was written"), "{text}");
    assert_eq!(statuses(&s, 13), ["stale", "ok", "ok"], "only the edit landed");
    s.ok(14, "undo", json!({}));
    assert_eq!(statuses(&s, 15), ["ok", "ok", "ok"], "the undo took the edit, not a regenerate");
    s.finish();
}

#[test]
fn background_generate_all_names_each_refusal() {
    let mut s = Session::start();
    // Free every worker: the number of rounds that reach a worker does not matter here.
    s.gate = std::sync::mpsc::channel::<()>().0;
    s.ok(1, "set_stock", json!({ "box": { "dx": 8.0, "dy": 8.0, "dz": 10.0 } }));
    s.ok(2, "add_tool", json!({ "catalog": "EM-0400-2FL" }));
    s.ok(3, "add_tool", json!({ "catalog": "EM-1000-4FL" }));
    let mut id = 4;
    for (wide, face) in [("Wide1", "After1"), ("Wide2", "After2")] {
        s.ok(id, "add_operation", json!({ "kind": "Pocket", "name": wide, "tool": "EM-1000-4FL", "params": {
            "top_z": { "reference": "fixed", "offset": 10.0 }, "bottom_z": { "reference": "fixed", "offset": 6.0 }
        } }));
        s.ok(id + 1, "add_operation", json!({ "kind": "Face", "name": face, "tool": "EM-0400-2FL" }));
        id += 2;
    }
    s.call(20, "generate", json!({}));
    assert_eq!(s.next()["id"], json!(20));
    let before = statuses(&s, 21);
    s.call(22, "generate", json!({ "all": true }));
    let done = s.next();
    assert_eq!(done["id"], json!(22), "{done}");
    let text = error_text(&done);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("generate: Wide1 - "), "{text}");
    assert!(lines.iter().any(|l| l.starts_with("Wide2 - ")), "{text}");
    assert_eq!(lines.last().copied(), Some("generated: After1, After2"), "{text}");
    s.ok(23, "undo", json!({}));
    assert_eq!(statuses(&s, 24), before, "one undo restores the statuses from before the call");
    s.finish();
}

/// #6837: `all: false` takes the background lane as `{}` does - its busy
/// guard while a worker runs, and the worker for what is not current.
#[test]
fn background_generate_all_false_is_the_unnamed_generate() {
    let s = three_faces();
    s.ok(9, "edit_operation", json!({ "name": "Third", "params": { "stepover": 2.0 } }));
    s.call(10, "generate", json!({ "all": false }));
    // `ok` asserts the next line answers 11: the worker holds 10.
    assert_eq!(statuses(&s, 11), ["ok", "ok", "stale"]);
    for (id, args) in [(12, json!({ "all": false })), (13, json!({ "name": "First", "all": false })), (14, json!({ "all": null }))] {
        s.call(id, "generate", args);
        let busy = s.next();
        assert_eq!(busy["id"], json!(id), "{busy}");
        assert!(error_text(&busy).contains("another generate is running"), "{busy}");
    }
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    assert_eq!(done["result"]["isError"], json!(false), "{done}");
    assert_eq!(keys(&done["result"]), ["Third"], "{done}");
    s.finish();
}
