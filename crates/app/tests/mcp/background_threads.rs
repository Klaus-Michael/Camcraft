//! #6374 (S4): the thread note on the rows of a background `generate`. The
//! rows are the rows of a synchronous generate, notes included. A row and
//! its notes are made in one call (`annotate_row` right after `op_view`,
//! both from `&self.env`), so the notes always describe the operation whose
//! verdict the row holds. A test that holds a later operation and changes the
//! notes of an operation that has landed needs a model whose thread record a
//! tool can remove, and no tool does: the record is dropped only by an update
//! that states none. So the order of the two calls is shown by the code, in
//! `advance`, and the equality with the synchronous rows is pinned here.
//!
//! Provenance: our own tests over our own server; the interface plate is the repo's own fixture.
//!
//! Gate map: covers app::mcp (background, op_thread_notes).

use super::*;

fn plate() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step").display().to_string()
}

fn strip(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().filter(|(k, _)| k.as_str() != "modeled_thread_notes").map(|(k, x)| (k.clone(), strip(x))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        other => other.clone(),
    }
}

/// Like `Session::ok`, with the 900 s wait of the plate: a STEP import and
/// a hole scan of the plate can take more than the shared 120 s on a
/// loaded build host.
fn ok_slow(s: &Session, id: i64, name: &str, args: Value) -> Value {
    s.call(id, name, args);
    let line = s.output.recv_timeout(Duration::from_secs(900)).expect("an answer within 900 s");
    let reply: Value = serde_json::from_str(&line).expect("one JSON object per line");
    assert_eq!(reply["id"], json!(id), "{reply}");
    assert_eq!(reply["result"]["isError"], json!(false), "{name}: {reply}");
    reply["result"]["structuredContent"].clone()
}

/// The plate with an "Open" Drill and a "Mill" Thread on the threaded group.
fn plate_session() -> (Session, i64) {
    let s = Session::start();
    ok_slow(&s, 1, "import_model", json!({ "path": plate(), "name": "part" }));
    let d = ok_slow(&s, 2, "detect_holes", json!({ "model": "part" }));
    let group = d["groups"].as_array().expect("groups").iter().position(|g| g["holes"].as_array().is_some_and(|h| h.iter().any(|x| x.get("modeled_thread").is_some()))).expect("a threaded group");
    ok_slow(&s, 3, "set_stock", json!({ "from_model": "part" }));
    ok_slow(&s, 4, "add_tool", json!({ "catalog": "DR-0680" }));
    ok_slow(&s, 5, "add_tool", json!({ "catalog": "TM-0600-P125" }));
    ok_slow(&s, 6, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    ok_slow(&s, 7, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    (s, i64::try_from(group).expect("group"))
}

#[test]
fn the_background_rows_equal_the_synchronous_rows_and_carry_the_same_notes() {
    let (s, group) = plate_session();
    s.call(10, "generate", json!({}));
    s.release();
    s.release();
    // The plate generates slowly: wait longer than the shared 120 s of `next`.
    let line = s.output.recv_timeout(Duration::from_secs(900)).expect("an answer");
    let done: Value = serde_json::from_str(&line).expect("JSON");
    assert_eq!(done["id"], json!(10), "{done}");
    let rows = done["result"]["structuredContent"]["generated"].clone();
    s.finish();
    let mut c = crate::Client::new();
    c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "DR-0680" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    c.ok("detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    c.ok("detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    let sync = c.ok("generate", json!({}))["generated"].clone();
    assert_eq!(rows, sync, "the background rows are the synchronous rows, notes included");
    assert!(rows.to_string().matches("modeled_thread_notes").count() == 2, "both operations hold the threaded holes: {rows}");
    assert_eq!(strip(&rows).to_string().matches("modeled_thread_notes").count(), 0);
}
