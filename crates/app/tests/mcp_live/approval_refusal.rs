//! Live MCP permission gate refusal text tests (#7842).
//! Gate map (M4.4): covers app::mcp::live.

use super::{call, face_job, ok};
use camcraft_app::commands::History;
use camcraft_app::mcp::answer_live;
use camcraft_app::world::new_world;
use serde_json::{json, Value};

#[test]
fn live_permission_gate_blocks_unapproved_post_file_writes_paths_and_machine_limits() {
    let world = new_world();
    let mut history = History::default();
    face_job(&world, &mut history);
    ok(&world, &mut history, 4, "generate", json!({}));
    ok(&world, &mut history, 5, "add_setup", json!({ "name": "Setup1" }));

    let tmp_dir = std::env::temp_dir().join(format!("camcraft-live-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("temp dir");

    let nc_path = tmp_dir.join("blocked.nc");
    let proj_path = tmp_dir.join("blocked.camproj");
    let tools_path = tmp_dir.join("blocked.camtools");
    let dxf_path = tmp_dir.join("blocked.dxf");
    let before_depth = history.done_len();

    let blocked_calls = [
        ("post", json!({ "output": nc_path.display().to_string() })),
        ("save_project", json!({})),
        ("save_project", json!({ "path": proj_path.display().to_string() })),
        ("export_tool_library", json!({ "path": tools_path.display().to_string() })),
        ("import_model", json!({ "path": tmp_dir.join("missing.stl").display().to_string() })),
        ("import_tool_library", json!({ "path": tmp_dir.join("missing.camtools").display().to_string() })),
        ("set_tool_body", json!({ "tool": "EM-0400-2FL", "path": tmp_dir.join("holder.step").display().to_string() })),
        ("import_dxf_fixture", json!({ "kind": "extruded", "path": dxf_path.display().to_string() })),
        ("export_fixture_dxf", json!({ "name": "MissingFixture", "path": dxf_path.display().to_string() })),
        ("load_machine", json!({ "builtin": "VMC 3-axis" })),
        ("edit_machine", json!({ "patch": { "model": "Injected" } })),
        ("set_setup_post", json!({ "setup": "Setup1", "post": "Haas" })),
        ("set_workholding_max_rpm", json!({ "setup": "Setup1", "max_rpm": 1500.0 })),
        ("set_setup_nose_to_axis", json!({ "setup": "Setup1", "nose_to_axis": 250.0 })),
        // #5455: the pivot offset moves what the index-swing check reads.
        ("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 21.0] })),
        // #3592: the trunnion mount moves every posted coordinate.
        ("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [310.0, 75.0, -162.5], "work_datum": "a_pivot" })),
    ];

    for (idx, (tool, args)) in blocked_calls.iter().enumerate() {
        let answer = answer_live(
            &world,
            &mut history,
            Some(&proj_path),
            &call(100 + idx as u64, tool, args.clone()),
        );
        let reply: Value = serde_json::from_str(&answer.reply.expect("reply")).expect("json");
        assert_eq!(
            reply["result"]["isError"],
            json!(true),
            "{tool} must be blocked without user approval: {reply}"
        );
        let raw_msg = reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        let msg = raw_msg.to_lowercase();
        assert!(
            msg.contains("approval"),
            "{tool} refusal should name explicit approval requirement: {msg}"
        );
        assert!(
            raw_msg.contains("in the CamCraft window")
                && raw_msg.contains(&format!("\"Approve {tool}?\""))
                && raw_msg.contains("Approve it there, then send the same call again with the same arguments")
                && raw_msg.contains(&format!("covers that one call and expires after {} s", camcraft_app::mcp::APPROVAL_LIFETIME.as_secs())),
            "{tool} refusal must explain where to approve, repeating the call, and expiry TTL: {raw_msg}"
        );
    }

    assert_eq!(history.done_len(), before_depth, "blocked calls must not mutate history");
    assert!(!nc_path.exists(), "blocked post must not write NC file");
    assert!(!proj_path.exists(), "blocked save_project must not write project file");
    assert!(!tools_path.exists(), "blocked export_tool_library must not write tool library");
    assert!(!dxf_path.exists(), "blocked export_fixture_dxf must not write DXF");
    assert!(camcraft_app::machine::document_of(&world).1.is_none());
    assert!(camcraft_app::setup_workholding::of(&world, Some("Setup1")).is_none());
    assert!(camcraft_app::rotary_stack::stated(&world, Some("Setup1")).is_none());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
