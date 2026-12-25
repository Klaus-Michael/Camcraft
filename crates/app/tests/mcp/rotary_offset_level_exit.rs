//! #7479 slice B: Rotary Offset's level end over MCP and in the project
//! file. The default writes no `level_exit_arc` key (old projects resave
//! byte for byte); `add_operation` and `edit_operation` set it through
//! the generic params patch, undo restores it, a save writes the key and
//! a reopen reads it back; every other ladder refuses it by name.
//!
//! Gate map: covers app::mcp (add_operation, edit_operation),
//! app::project::approach (ApproachDto level_exit_arc),
//! app::operation::types::sane_one_kind.

use serde_json::{Value, json};

use super::{Client, tmp_dir};

fn client() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c
}

fn level_exit(c: &mut Client) -> Value {
    let job = c.ok("get_job", json!({}));
    job["operations"][0]["params"]["rotary_offset"]["links"]["approach"]["level_exit_arc"].clone()
}

fn arc(on: bool) -> Value {
    json!({ "links": { "approach": { "level_exit_arc": on } } })
}

#[test]
fn the_straight_lift_writes_no_key_and_the_arc_edits_and_undoes() {
    let mut c = client();
    c.ok("add_operation", json!({ "kind": "Rotary Offset", "tool": "BN-0600", "name": "RO" }));
    assert_eq!(level_exit(&mut c), Value::Null, "the default writes no key");
    c.ok("edit_operation", json!({ "name": "RO", "params": arc(true) }));
    assert_eq!(level_exit(&mut c), json!(true));
    c.ok("undo", json!({}));
    assert_eq!(level_exit(&mut c), Value::Null, "undo restores the straight lift");
}

#[test]
fn add_operation_takes_the_arc_and_the_file_keeps_it() {
    let dir = tmp_dir("level-exit-7479");
    let mut c = client();
    c.ok("add_operation", json!({ "kind": "Rotary Offset", "tool": "BN-0600", "name": "RO", "params": arc(true) }));
    assert_eq!(level_exit(&mut c), json!(true));
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    let text = std::fs::read_to_string(&path).expect("saved");
    assert!(text.contains("\"level_exit_arc\": true") || text.contains("\"level_exit_arc\":true"), "{text}");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": path.display().to_string() }));
    assert_eq!(level_exit(&mut d), json!(true), "the arc loads back");
    // Off again, the key leaves the file.
    d.ok("edit_operation", json!({ "name": "RO", "params": arc(false) }));
    d.ok("save_project", json!({ "path": path.display().to_string() }));
    let text = std::fs::read_to_string(&path).expect("saved");
    assert!(!text.contains("level_exit_arc"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_ladder_refuses_the_level_end_arc_by_name() {
    let mut c = client();
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "3D Pocket", "tool": "EM-0600-4FL", "name": "P3" }));
    let msg = c.refused("edit_operation", json!({ "name": "P3", "params": arc(true) }));
    assert!(msg.contains("read by Rotary Offset only"), "{msg}");
}
