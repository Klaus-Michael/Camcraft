//! #6374 (S6b): `replace_threads` and `restore_threads` over MCP, as an agent
//! uses them: import, list, replace, detect the holes, generate, post. The
//! answers say that the model changed and which operation cuts each thread.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::Path;

use crate::Client;
use serde_json::{Value, json};

#[path = "replace_threads_flow.rs"]
mod flow;

fn plate() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step").display().to_string()
}

fn imported() -> Client {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    c
}

fn thread(d: &Value, label: &str) -> Value {
    d["threads"].as_array().expect("threads").iter().find(|t| t["label"] == json!(label)).cloned().unwrap_or_else(|| panic!("no {label}: {d}"))
}

fn id(c: &mut Client, label: &str) -> u64 {
    thread(&c.ok("list_threads", json!({ "model": "part" })), label)["id"].as_u64().expect("an id")
}

#[test]
fn the_steps_of_the_tool_text_lead_to_a_posted_thread() {
    let mut c = imported();
    let m8 = id(&mut c, "M8x1.25");
    let done = c.ok("replace_threads", json!({ "model": "part", "threads": [m8] }));
    assert_eq!(done["replaced"], json!([{ "id": m8, "thread": "M8x1.25", "tap_drill_mm": 6.8 }]), "{done}");
    assert!(done["note"].as_str().is_some_and(|n| n.contains("The model changed") && n.contains("must cut the thread")), "{done}");
    let row = thread(&done, "M8x1.25");
    assert_eq!((row["state"].as_str(), row["replaceable"].as_bool()), (Some("replaced"), Some(false)), "{row}");
    assert_eq!(row["replaced"]["cut_by"], json!([]), "no operation cuts it yet: {row}");
    assert_eq!(thread(&done, "M6x1")["replaced"], Value::Null);
    assert_eq!(thread(&done, "M6x1")["replaceable"], json!(true), "the other thread can still follow");

    c.ok("set_stock", json!({ "box": { "dx": 52.0, "dy": 24.0, "dz": 5.0 }, "origin": [26.0, 12.0, 0.0] }));
    for tool in ["DR-0680", "TAP-M8"] {
        c.ok("add_tool", json!({ "catalog": tool }));
    }
    for (tool, name) in [("DR-0680", "Open"), ("TAP-M8", "Tap")] {
        c.ok("add_operation", json!({ "kind": "Drill", "tool": tool, "source": "part", "name": name }));
        c.ok("add_picked_hole", json!({ "name": name, "at": [29.4, 12.0, 2.5] }));
    }
    let open = c.ok("list_threads", json!({ "model": "part" }));
    assert_eq!(thread(&open, "M8x1.25")["replaced"]["cut_by"], Value::Null, "not generated is not known: {open}");
    assert!(open["cut_by_unknown"].as_str().is_some_and(|w| w.contains("Open")), "{open}");
    let generated = c.ok("generate", json!({}));
    for r in generated["generated"].as_array().expect("rows") {
        assert_eq!(r["status"], json!("ok"), "{generated}");
        assert_eq!(r["modeled_thread_notes"][0]["replaced"], json!(true), "{generated}");
    }
    let listed = c.ok("list_threads", json!({ "model": "part" }));
    assert!(listed.get("cut_by_unknown").is_none(), "{listed}");
    let listed = thread(&listed, "M8x1.25");
    assert_eq!(listed["replaced"]["cut_by"], json!(["Tap"]), "the drill cuts no thread: {listed}");
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(thread(&d, "M8x1.25")["replaced"], json!(true), "{d}");
    assert_eq!(thread(&d, "M6x1")["replaced"], json!(false), "{d}");
    let out = std::env::temp_dir().join(format!("camcraft-6374-mcp-{}.nc", std::process::id()));
    c.ok("post", json!({ "output": out.display().to_string(), "post": "Haas" }));
    let nc = std::fs::read_to_string(&out).expect("posted");
    let _ = std::fs::remove_file(&out);
    assert!(nc.contains("G84"), "{nc}");
}

#[test]
fn a_refusal_is_named_and_replaces_none_and_a_restore_is_one_step() {
    let mut c = imported();
    let m6 = id(&mut c, "M6x1");
    let before = c.ok("list_threads", json!({ "model": "part" }));
    let (failed, why) = c.call("replace_threads", json!({ "model": "part", "threads": [m6, 77] }));
    assert!(failed && why.as_str().is_some_and(|w| w.contains("no modeled thread 77")), "{why}");
    for bad in [json!([]), json!(["0"]), json!([-1]), json!(m6)] {
        let (failed, why) = c.call("replace_threads", json!({ "model": "part", "threads": bad }));
        assert!(failed, "{why}");
    }
    assert!(c.call("replace_threads", json!({ "model": "gone", "threads": [m6] })).0);
    assert_eq!(c.ok("list_threads", json!({ "model": "part" })), before, "nothing changed");
    c.ok("replace_threads", json!({ "model": "part", "threads": [m6] }));
    let (failed, why) = c.call("detect_threads", json!({ "model": "part" }));
    assert!(failed && why.as_str().is_some_and(|w| w.contains("restore_threads")), "{why}");
    let back = c.ok("restore_threads", json!({ "model": "part", "threads": [m6] }));
    assert_eq!(back["threads"], before["threads"], "{back}");
    c.ok("undo", json!({}));
    assert_eq!(thread(&c.ok("list_threads", json!({ "model": "part" })), "M6x1")["state"], json!("replaced"));
    c.ok("undo", json!({}));
    assert_eq!(c.ok("list_threads", json!({ "model": "part" })), before);
}

#[test]
fn an_update_from_the_file_says_that_the_callouts_went() {
    let mut c = imported();
    let m6 = id(&mut c, "M6x1");
    c.ok("replace_threads", json!({ "model": "part", "threads": [m6] }));
    let again = c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    assert_eq!(again["thread_callouts_removed"], json!(1), "{again}");
    assert_eq!(thread(&c.ok("list_threads", json!({ "model": "part" })), "M6x1")["state"], json!("ready"));
}

/// `replaceable` is what `replace_threads` takes, for a left-hand thread and
/// for one that the scan could not verify too.
#[test]
fn replaceable_says_what_the_replacement_takes() {
    let mut c = imported();
    let file = std::env::temp_dir().join(format!("camcraft-6374-ready-{}.camproj", std::process::id()));
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("json");
    for (key, value, state) in [("hand", json!("right"), "ready"), ("hand", json!("left"), "left_hand"), ("unverified", json!(["partial thread"]), "not_verified")] {
        let mut d = doc.clone();
        let row = d["entities"].as_array_mut().expect("rows").iter_mut().find(|e| e["name"] == json!("part")).expect("the part");
        row["modeled_threads"]["threads"][0][key] = value;
        std::fs::write(&file, d.to_string()).expect("written");
        let mut c = Client::new();
        c.ok("open_project", json!({ "path": file.display().to_string() }));
        let row = c.ok("list_threads", json!({ "model": "part" }))["threads"][0].clone();
        assert_eq!(row["state"], json!(state), "{row}");
        assert_eq!(row["replaceable"], json!(state == "ready"), "{row}");
        assert_eq!(c.call("replace_threads", json!({ "model": "part", "threads": [0] })).0, state != "ready", "{row}");
    }
    let _ = std::fs::remove_file(&file);
}

/// A tagged fixture keeps its modeled threads: `replaceable` says false and why, as the tool does.
#[test]
fn a_fixture_reads_as_not_replaceable_with_its_reason() {
    let mut c = imported();
    let before = thread(&c.ok("list_threads", json!({ "model": "part" })), "M8x1.25");
    assert_eq!((before["replaceable"].as_bool(), before["not_replaceable_reason"].clone()), (Some(true), Value::Null), "{before}");
    c.ok("add_fixture", json!({ "model": "part" }));
    let after = thread(&c.ok("list_threads", json!({ "model": "part" })), "M8x1.25");
    assert_eq!(after["replaceable"], json!(false), "{after}");
    assert!(after["not_replaceable_reason"].as_str().is_some_and(|w| w.contains("fixture")), "{after}");
    let (failed, why) = c.call("replace_threads", json!({ "model": "part", "threads": [after["id"].clone()] }));
    assert!(failed && why.to_string().contains("fixture"), "{why}");
}
