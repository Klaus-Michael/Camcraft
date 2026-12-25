//! #6137 slice 1: a tool's stated maximum chip load is set by the undoable
//! tool command and the MCP `edit_tool`, refused by name when it is not a
//! finite number over zero, and kept by the project file (the v103 step);
//! a file without it loads and saves again byte for byte.
//! Provenance: issue #6137; our own fixtures over our own commands.

use camcraft_app::commands::ChangeTool;
use camcraft_app::cutting_limits::Limits;
use camcraft_app::model;
use camcraft_app::project;
use serde_json::json;

use super::{catalog_tool, faced_doc};

const MILL: &str = "EM-0400-2FL";

fn stated(world: &flecs_ecs::prelude::World) -> Option<f64> {
    let e = model::find_by_name(world, MILL).expect("mill");
    model::tool_of(world, &e).expect("tool").max_chip_load
}

fn with_limit(v: Option<f64>) -> camcraft_app::tools::Tool {
    camcraft_app::tools::Tool { max_chip_load: v, ..catalog_tool(MILL) }
}

#[test]
fn the_command_refuses_an_unusable_limit_by_name_and_undo_restores_the_old_one() {
    let (world, mut h) = faced_doc();
    assert_eq!(stated(&world), None, "the catalog states no limit");
    for bad in [f64::NAN, f64::INFINITY, 0.0, -0.05] {
        let why = ChangeTool::new(&world, MILL, with_limit(Some(bad))).err().map(|e| e.to_string());
        assert!(why.as_deref().is_some_and(|w| w.contains("maximum chip load")), "{bad}: {why:?}");
    }
    h.execute(&world, ChangeTool::new(&world, MILL, with_limit(Some(0.05))).expect("0.05 is a limit"));
    h.execute(&world, ChangeTool::new(&world, MILL, with_limit(Some(0.07))).expect("0.07 is a limit"));
    assert_eq!(stated(&world), Some(0.07));
    assert!(h.undo(&world));
    assert_eq!(stated(&world), Some(0.05), "undo restores the old limit");
    assert!(h.undo(&world));
    assert_eq!(stated(&world), None, "undo restores no limit");
}

#[test]
fn the_tools_limit_is_the_chip_load_limit_the_edits_are_judged_by() {
    let (world, mut h) = faced_doc();
    h.execute(&world, ChangeTool::new(&world, MILL, with_limit(Some(0.05))).expect("limit"));
    let lim = Limits::judged(&world, None).with_tool_chip_load(stated(&world));
    assert_eq!(lim.max_chip_load, Some(0.05));
    assert_eq!(Limits::judged(&world, None).with_tool_chip_load(None).max_chip_load, None, "absent checks nothing");
}

#[test]
fn a_file_without_the_key_loads_and_saves_again_byte_for_byte_and_a_stated_one_steps_to_v103() {
    let dir = std::env::temp_dir().join(format!("camcraft-6137-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (world, mut h) = faced_doc();
    let old = dir.join("old.camproj");
    project::save(&world, &old).expect("saves");
    let text = std::fs::read_to_string(&old).expect("saved");
    assert!(!text.contains("max_chip_load"), "no limit, no key");
    let again = camcraft_app::world::new_world();
    project::load(&again, &old).expect("an old file loads");
    assert_eq!(project::save_text(&again).expect("saves again"), text, "an old file saves again byte for byte");
    // A stated limit steps the file to v103 and comes back.
    h.execute(&world, ChangeTool::new(&world, MILL, with_limit(Some(0.05))).expect("limit"));
    let new = dir.join("new.camproj");
    project::save(&world, &new).expect("saves");
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&new).expect("saved")).expect("json");
    assert_eq!(saved["version"], json!(project::MAX_CHIP_LOAD_PROJECT_VERSION), "a stated limit steps the file");
    let back = camcraft_app::world::new_world();
    project::load(&back, &new).expect("a v103 file loads");
    assert_eq!(stated(&back), Some(0.05), "the limit survives the round trip");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_states_and_clears_the_limit_and_refuses_an_unusable_one_by_name() {
    let mut server = camcraft_app::mcp::Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("the server answers");
    let (refused, body) = mcp(&mut server, "add_tool", json!({ "catalog": MILL }));
    assert!(!refused, "{body}");
    let (refused, body) = mcp(&mut server, "edit_tool", json!({ "name": MILL, "patch": { "max_chip_load": 0.05 } }));
    assert!(!refused, "{body}");
    assert_eq!(body["definition"]["max_chip_load"], json!(0.05), "{body}");
    for bad in [json!(0.0), json!(-0.05)] {
        let (refused, body) = mcp(&mut server, "edit_tool", json!({ "name": MILL, "patch": { "max_chip_load": bad } }));
        assert!(refused && body.to_string().contains("maximum chip load"), "{bad}: {body}");
    }
    let (refused, body) = mcp(&mut server, "edit_tool", json!({ "name": MILL, "patch": { "max_chip_load": null } }));
    assert!(!refused, "{body}");
    assert_eq!(body["definition"].get("max_chip_load"), None, "{body}");
}

fn mcp(server: &mut camcraft_app::mcp::Server, name: &str, args: serde_json::Value) -> (bool, serde_json::Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a request gets a response");
    let result = &reply["result"];
    let refused = result["isError"] == json!(true);
    (refused, if refused { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
}
