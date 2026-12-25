//! #8072: the 3D Finish stock to leave through the MCP tools: listed with
//! its default and its rule, set by add and edit, refused by name when it
//! is negative or the tool is no ball-nose, and undone.
//! Provenance: our own box fixture.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::json;

#[test]
fn stock_to_leave_is_listed_added_edited_refused_and_undone() {
    let dir = tmp_dir("finish3d-leave");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let kinds = c.ok("list_operation_types", json!({ "kind": "3D Finish" }));
    let fields = kinds["kinds"][0]["fields"].as_array().expect("fields");
    let row = fields.iter().find(|f| f["name"] == "stock_to_leave").expect("listed");
    assert_eq!((&row["type"], &row["default"]), (&json!("number"), &json!(0.0)), "{row}");
    let says = row["description"].as_str().unwrap_or_default();
    assert!(says.contains("Ball-nose only") && says.contains("holds the post"), "{says}");

    c.ok("import_model", json!({ "path": stl }));
    c.ok("set_stock", json!({ "box": { "dx": 46.0, "dy": 46.0, "dz": 16.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    let leave = |c: &mut Client| c.ok("get_job", json!({}))["operations"][0]["params"]["finish3d"]["stock_to_leave"].clone();
    c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600", "source": "block", "name": "Semi", "params": { "stock_to_leave": 0.3 } }));
    assert_eq!(leave(&mut c), json!(0.3));
    let edit = c.ok("edit_operation", json!({ "name": "Semi", "params": { "stock_to_leave": 0.2 } }));
    assert_eq!(edit["params"]["finish3d"]["stock_to_leave"], json!(0.2));
    let bad = c.refused("edit_operation", json!({ "name": "Semi", "params": { "stock_to_leave": -0.1 } }));
    assert!(bad.contains("stock to leave must be 0 or more"), "{bad}");
    let flat = c.refused("add_operation", json!({ "kind": "3D Finish", "tool": "EM-1000-4FL", "source": "block", "name": "Flat", "params": { "stepdown": 1.0, "stock_to_leave": 0.3 } }));
    assert!(flat.contains("leaves stock with a ball-nose only"), "{flat}");
    assert_eq!(leave(&mut c), json!(0.2), "a refused edit changes nothing");
    c.ok("undo", json!({}));
    assert_eq!(leave(&mut c), json!(0.3));
}
