//! #8424: a grooving/parting blade whose corner radius is more than half
//! its width is refused by name at each door a tool enters by: `AddTool`
//! (the rack), `ChangeTool`, MCP `add_tool` and `edit_tool`, the library
//! parse, a library file import, and the project load. A saved project
//! that already holds such a blade is refused with the rack's words, not
//! a crash. A full-radius blade (corner exactly half the width) enters.
//! Provenance: our own fixtures over our own tool law.

use camcraft_app::commands::{AddTool, ChangeTool, History};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tool_library::parse_tool_library;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use serde_json::{Value, json};

use super::control_chars::{call, server};

const WHY: &str = "a grooving blade's corner radius 2 mm is more than half its 3 mm width";

/// The issue's blade: a 20 mm body, 3 mm wide, with corner `corner_r`.
fn blade(corner_r: f64) -> Tool {
    let (_, base) = catalog().into_iter().find(|(n, _)| *n == "GT-0300").expect("the shipped 3 mm blade");
    Tool { diameter: 20.0, width: 3.0, corner_r, ..base }
}

#[test]
fn the_rack_and_a_tool_edit_refuse_the_blade_by_name() {
    let world = new_world();
    let added = AddTool::new(&world, "GT", blade(2.0)).err().expect("the add was refused").to_string();
    assert!(added.contains(&format!("tool 'GT': {WHY}")), "{added}");
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "GT", blade(1.5)).expect("a full-radius blade enters"));
    let changed = ChangeTool::new(&world, "GT", blade(2.0)).err().expect("the edit was refused").to_string();
    assert!(changed.contains(&format!("tool 'GT': {WHY}")), "{changed}");
}

#[test]
fn mcp_add_and_edit_refuse_the_blade_by_name() {
    let mut s = server();
    let (err, text) = call(&mut s, "add_tool", json!({ "name": "GT", "definition": project::tool_to_json(&blade(2.0)) }));
    assert!(err && text.as_str().is_some_and(|t| t.contains(WHY)), "{text}");
    let (err, text) = call(&mut s, "add_tool", json!({ "name": "GT", "definition": project::tool_to_json(&blade(1.5)) }));
    assert!(!err, "a full-radius blade enters: {text}");
    let (err, text) = call(&mut s, "edit_tool", json!({ "name": "GT", "patch": { "corner_r": 2.0 } }));
    assert!(err && text.as_str().is_some_and(|t| t.contains(WHY)), "{text}");
    let (_, job) = call(&mut s, "get_job", json!({}));
    assert_eq!(job["tools"][0]["definition"]["corner_r"], json!(1.5), "the refused edit left the tool as it was: {job}");
}

#[test]
fn a_library_parse_and_a_file_import_refuse_the_blade_by_name() {
    let rows = json!([{ "name": "GT", "definition": project::tool_to_json(&blade(2.0)) }]);
    let msg = parse_tool_library(&rows.to_string()).expect_err("the library was read");
    assert_eq!(msg, format!("tool 'GT' is refused: {WHY}"));
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shop.json");
    std::fs::write(&path, rows.to_string()).expect("write");
    let mut s = server();
    let (err, text) = call(&mut s, "import_tool_library", json!({ "path": path }));
    assert!(err && text.as_str().is_some_and(|t| t.contains(WHY)), "{text}");
    let (_, job) = call(&mut s, "get_job", json!({}));
    assert_eq!(job["tools"], json!([]), "the refusal left a tool");
}

#[test]
fn a_saved_project_holding_the_blade_is_refused_by_name_not_a_crash() {
    let mut file = super::saved();
    let tool = super::saved_tool(&mut file);
    *tool = project::tool_to_json(&blade(2.0));
    match project::open(&new_world(), &file.to_string()) {
        Err(ProjectError::Corrupt(msg)) => assert!(msg.contains(&format!("tool 'T1': {WHY}")), "{msg}"),
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
    let tool = super::saved_tool(&mut file);
    tool["corner_r"] = json!(1.5);
    project::open(&new_world(), &file.to_string()).expect("a full-radius blade loads");
}

#[test]
fn the_catalog_part_off_job_with_a_two_mm_corner_is_refused_at_load() {
    let text = include_str!("../../../../examples/catalog/turning/groove-part-off/groove-part-off.camproj");
    project::open(&new_world(), text).expect("the shipped job loads");
    let mut file: Value = serde_json::from_str(text).expect("json");
    let mut blades = 0;
    for e in file["entities"].as_array_mut().expect("entities") {
        if e["tool"]["kind"] == json!("groove") {
            e["tool"]["corner_r"] = json!(2.0);
            blades += 1;
        }
    }
    assert_eq!(blades, 1, "the job holds one blade");
    match project::open(&new_world(), &file.to_string()) {
        Err(ProjectError::Corrupt(msg)) => assert!(msg.contains(WHY), "{msg}"),
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
}
