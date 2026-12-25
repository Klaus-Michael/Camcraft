//! #4596: MCP model groups use the same one-step app commands as the UI.
//! Provenance: our own MCP integration tests over this repository's command
//! layer.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::json;

// #6122: shared geometries, the Browser's other named section.
#[path = "shared_geometry.rs"]
mod shared_geometry;

fn with_parts(tag: &str) -> Client {
    let dir = tmp_dir(tag);
    let stl = dir.join("part.stl");
    write_box_stl(&stl);
    let path = stl.display().to_string();
    let mut client = Client::new();
    client.ok("import_model", json!({ "path": path, "name": "Left" }));
    client.ok("import_model", json!({ "path": path, "name": "Right" }));
    client.ok("import_model", json!({ "path": path, "name": "Clamp" }));
    client
}

fn job(client: &mut Client) -> serde_json::Value {
    client.ok("get_job", json!({}))
}

#[test]
fn mcp_group_commands_list_rename_move_remove_and_delete() {
    let mut client = with_parts("model-groups-basic");
    let created = client.ok(
        "create_model_group",
        json!({ "label": "Sheet parts", "members": ["Left", "Right"] }),
    );
    assert_eq!(created["key"], json!("ModelGroup1"));
    assert_eq!(created["members"], json!(["Left", "Right"]));
    let first = job(&mut client);
    assert_eq!(first["models"].as_array().expect("models").len(), 3);
    assert_eq!(first["model_groups"][0]["name"], json!("Sheet parts"));

    let renamed = client.ok(
        "rename_model_group",
        json!({ "name": "Sheet parts", "label": "Selected plates" }),
    );
    assert_eq!(renamed["key"], json!("ModelGroup1"));
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["name"],
        json!("Sheet parts")
    );

    client.ok(
        "move_model_to_group",
        json!({ "model": "Clamp", "group": "ModelGroup1" }),
    );
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right", "Clamp"])
    );
    client.ok("undo", json!({}));
    client.ok("remove_model_from_group", json!({ "model": "Right" }));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left"])
    );
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right"])
    );

    client.ok("delete_model_group", json!({ "name": "ModelGroup1" }));
    let after = job(&mut client);
    assert_eq!(after["model_groups"], json!([]));
    assert_eq!(after["models"].as_array().expect("models").len(), 3);
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right"])
    );
}

#[test]
fn complete_membership_moves_between_groups_as_one_undo_step() {
    let mut client = with_parts("model-groups-members");
    client.ok(
        "create_model_group",
        json!({ "label": "First", "members": ["Left"] }),
    );
    client.ok(
        "create_model_group",
        json!({ "label": "Second", "members": ["Right", "Clamp"] }),
    );
    client.ok(
        "set_model_group_members",
        json!({ "name": "First", "members": ["Right", "Left"] }),
    );
    let moved = job(&mut client);
    assert_eq!(
        moved["model_groups"][0]["members"],
        json!(["Right", "Left"])
    );
    assert_eq!(moved["model_groups"][1]["members"], json!(["Clamp"]));
    client.ok("undo", json!({}));
    let restored = job(&mut client);
    assert_eq!(restored["model_groups"][0]["members"], json!(["Left"]));
    assert_eq!(
        restored["model_groups"][1]["members"],
        json!(["Right", "Clamp"])
    );
}

#[test]
fn invalid_member_refuses_without_changing_the_job() {
    let mut client = with_parts("model-groups-invalid");
    client.ok(
        "create_model_group",
        json!({ "label": "First", "members": ["Left"] }),
    );
    let before = job(&mut client);
    let error = client.refused(
        "set_model_group_members",
        json!({ "name": "First", "members": ["Right", "Missing"] }),
    );
    assert!(error.contains("Missing"), "{error}");
    assert_eq!(job(&mut client), before);
}

#[test]
fn live_group_tools_appear_in_the_reference_table() {
    let tools = camcraft_app::mcp::catalog::tool_names();
    let reference = camcraft_app::mcp::catalog::reference_markdown();
    for name in [
        "create_model_group",
        "rename_model_group",
        "set_model_group_members",
        "delete_model_group",
        "move_model_to_group",
        "remove_model_from_group",
        "move_model_group",
        "rotate_model_group",
    ] {
        assert!(tools.contains(&name), "{name}");
        assert!(reference.contains(&format!("| `{name}` |")), "{name}");
    }
}

#[test]
fn mcp_group_transforms_cover_every_axis_setup_and_exact_undo() {
    let mut client = with_parts("model-groups-transform");
    client.ok(
        "create_model_group",
        json!({ "label": "Sheet parts", "members": ["Left", "Right"] }),
    );
    client.ok("add_setup", json!({}));
    let baseline = job(&mut client)["models"].clone();
    for (axis, explicit) in [("x", false), ("y", true), ("z", false)] {
        let mut args = json!({ "name": "Sheet parts", "axis": axis, "distance": 3.25 });
        if explicit {
            args["setup"] = json!("Setup1");
        }
        let moved = client.ok("move_model_group", args);
        assert_eq!(moved["group"], json!({ "key": "ModelGroup1", "label": "Sheet parts" }));
        assert_eq!(moved["setup"], json!("Setup1"));
        assert_eq!(moved["axis"], json!(axis));
        assert_eq!(moved["members"].as_array().expect("members").len(), 2);
        assert!(moved["pivot"].as_array().is_some_and(|pivot| pivot.len() == 3));
        client.ok("undo", json!({}));
        assert_eq!(
            job(&mut client)["models"],
            baseline,
            "one undo restores all members for {axis}"
        );
    }
    for (axis, explicit) in [("x", true), ("y", false), ("z", true)] {
        let mut args = json!({ "name": "ModelGroup1", "axis": axis, "degrees": 20.0 });
        if explicit {
            args["setup"] = json!("Setup1");
        }
        let rotated = client.ok("rotate_model_group", args);
        assert_eq!(rotated["axis"], json!(axis));
        assert_eq!(rotated["degrees"], json!(20.0));
        client.ok("undo", json!({}));
        assert_eq!(
            job(&mut client)["models"],
            baseline,
            "one undo restores all rotations for {axis}"
        );
    }
}

#[test]
fn mcp_group_transforms_report_followers_warnings_and_refuse_atomically() {
    let mut client = with_parts("model-groups-transform-output");
    client.ok(
        "create_model_group",
        json!({ "label": "Pair", "members": ["Left", "Right"] }),
    );
    client.ok("set_stock", json!({ "from_model": "Left" }));
    client.ok("add_fixture", json!({ "model": "Clamp" }));
    let before = job(&mut client);
    let moved = client.ok(
        "move_model_group",
        json!({ "name": "Pair", "axis": "z", "distance": -2.0 }),
    );
    assert!(
        moved["following_stock"]
            .as_array()
            .is_some_and(|stock| stock.len() == 1),
        "{moved}"
    );
    assert!(
        moved["warnings"].as_array().is_some_and(|warnings| !warnings.is_empty()),
        "{moved}"
    );
    client.ok("undo", json!({}));
    let restored = job(&mut client);
    assert_eq!(restored["models"], before["models"]);
    assert_eq!(restored["setups"], before["setups"]);
    assert_eq!(restored["model_groups"], before["model_groups"]);

    let stable = job(&mut client);
    let refused = client.refused(
        "rotate_model_group",
        json!({ "name": "Pair", "axis": "around", "degrees": 30.0 }),
    );
    assert!(refused.contains("axis"), "{refused}");
    assert_eq!(job(&mut client), stable, "a refusal enters no history or write");

    client.ok(
        "create_model_group",
        json!({ "label": "Empty", "members": [] }),
    );
    let invalid = job(&mut client);
    let refused = client.refused(
        "move_model_group",
        json!({ "name": "Empty", "axis": "x", "distance": 5.0 }),
    );
    assert!(refused.contains("no members"), "{refused}");
    assert_eq!(job(&mut client), invalid);
}
