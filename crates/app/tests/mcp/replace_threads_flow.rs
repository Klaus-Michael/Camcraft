//! #6374 (S6b): the whole life of one replacement over MCP: replace, undo,
//! redo, save and open, a second import of the same file, and the delete of
//! the operation that cuts the replaced bore. Each step says what the list of
//! threads and the hole list show after it.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::Path;

use crate::Client;
use serde_json::{Value, json};

fn plate() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step").display().to_string()
}

fn m8(c: &mut Client) -> Value {
    let d = c.ok("list_threads", json!({ "model": "part" }));
    d["threads"].as_array().expect("threads").iter().find(|t| t["label"] == json!("M8x1.25")).cloned().unwrap_or_else(|| panic!("no M8: {d}"))
}

fn state(c: &mut Client) -> String {
    m8(c)["state"].as_str().unwrap_or("").to_owned()
}

#[test]
fn a_replacement_survives_undo_redo_save_and_open_and_goes_with_a_second_import() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    let id = m8(&mut c)["id"].as_u64().expect("an id");
    c.ok("replace_threads", json!({ "model": "part", "threads": [id] }));
    assert_eq!(state(&mut c), "replaced");
    c.ok("undo", json!({}));
    assert_ne!(state(&mut c), "replaced", "undo brings the thread back");
    c.ok("redo", json!({}));
    assert_eq!(state(&mut c), "replaced", "redo replays the bore");

    for tool in ["DR-0680", "TAP-M8"] {
        c.ok("add_tool", json!({ "catalog": tool }));
    }
    c.ok("set_stock", json!({ "box": { "dx": 52.0, "dy": 24.0, "dz": 5.0 }, "origin": [26.0, 12.0, 0.0] }));
    for (tool, name) in [("DR-0680", "Open"), ("TAP-M8", "Tap")] {
        c.ok("add_operation", json!({ "kind": "Drill", "tool": tool, "source": "part", "name": name }));
        c.ok("add_picked_hole", json!({ "name": name, "at": [29.4, 12.0, 2.5] }));
    }
    c.ok("generate", json!({}));

    let file = std::env::temp_dir().join(format!("camcraft-6374-flow-{}.cc", std::process::id()));
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file.display().to_string() }));
    let _ = std::fs::remove_file(&file);
    assert_eq!(state(&mut d), "replaced", "the project file keeps the bore");
    let holes = d.ok("detect_holes", json!({ "model": "part" }));
    let seen: Vec<&Value> = holes["threads"].as_array().expect("threads").iter().filter(|t| t["label"] == json!("M8x1.25")).collect();
    assert_eq!(seen.len(), 1, "{holes}");
    assert_eq!(seen[0]["replaced"], json!(true), "{holes}");

    c.ok("delete_operation", json!({ "name": "Tap" }));
    assert_eq!(state(&mut c), "replaced", "a deleted operation leaves the bore");
    assert!(m8(&mut c)["replaced"]["cut_by"].as_array().is_none_or(|a| !a.iter().any(|n| n == "Tap")));

    let again = c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    assert!(again["thread_callouts_removed"].as_u64().is_some_and(|n| n >= 1), "{again}");
    assert_ne!(state(&mut c), "replaced", "a second import of the file brings the thread back");
}
