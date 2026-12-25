//! #6762 part 1b: Rotary Flow's tangential lead over MCP - the same
//! file key as Rotary Guided's (`pass_lead`, `{"tangential":
//! {"radius": r}}`). `add_operation` takes it in its params patch,
//! a later edit keeps it, `edit_operation` refuses a radius not above 0
//! by name, and `null` turns the lead off (the key leaves the op).
//!
//! Gate map: covers app::mcp (add, edit), app::project (the rotary_flow
//! DTO's lead key), app::operation (the stored door).

use serde_json::json;

use super::{Client, tmp_dir, write_box_stl};

#[test]
fn rotary_flow_takes_the_tangential_lead_and_null_turns_it_off() {
    let dir = tmp_dir("rotary-flow-lead");
    let stl = dir.join("box.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let lead = json!({ "tangential": { "radius": 1.5 } });
    c.ok("add_operation", json!({ "kind": "rotary_flow", "tool": "BN-0600", "name": "F1", "source": "box", "params": { "pass_lead": lead } }));
    let text = c.ok("edit_operation", json!({ "name": "F1", "params": { "feed": 650.0 } }))["params"].to_string();
    assert!(text.contains("\"pass_lead\":{\"tangential\":{\"radius\":1.5}}"), "the lead rides the op: {text}");
    for bad in [0.0, -1.0] {
        let why = c.refused("edit_operation", json!({ "name": "F1", "params": { "pass_lead": { "tangential": { "radius": bad } } } }));
        assert!(why.contains("tangential lead radius"), "{bad}: {why}");
    }
    let text = c.ok("edit_operation", json!({ "name": "F1", "params": { "pass_lead": null } }))["params"].to_string();
    assert!(!text.contains("pass_lead"), "null turns the lead off: {text}");
    let _ = std::fs::remove_dir_all(dir);
}
