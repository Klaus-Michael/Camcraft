//! #1186: a project whose tool has unusable numbers is refused by the
//! tool's name and the rule it breaks, in plain words - never a debug
//! dump of the whole definition. Driven through the real loader
//! (`project::open`) on a saved file with one field broken.
//! #8000: a control character in a tool name, at the load and at each
//! other door a name enters by (`control_chars`).
//! #8065: the same law for setup and operation names
//! (`setup_operation_names`).
//! #8424: a grooving blade's corner over half its width, at each door
//! (`groove_corner`).
//!
//! Gate map (#1186): covers app::project (validate: the tool arm),
//! tools::tool_sanity, tools::tool_name, app::tool_library,
//! app::commands (tool, tool_import, tool_rename, setup, operation).
//! Lane shape (M4.4): runs in seconds.
//!
//! Provenance: our own fixtures over our own load law.

use serde_json::{Value, json};

use camcraft_app::commands::{AddTool, History};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tools::{ToolKind, catalog};
use camcraft_app::world::new_world;

#[path = "project_tool_refusal/control_chars.rs"]
mod control_chars;
#[path = "project_tool_refusal/groove_corner.rs"]
mod groove_corner;
#[path = "project_tool_refusal/setup_operation_names.rs"]
mod setup_operation_names;

/// A saved project with one catalog end mill named "T1", as JSON.
fn saved() -> Value {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).map(|(_, t)| t).expect("an end mill");
    h.execute(&world, AddTool::new(&world, "T1", tool).expect("add"));
    // One file for each call: the tests run in parallel, and a shared
    // path lets one test remove the file while another reads it.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("camcraft-1186-{}-{n}.camcraft", std::process::id()));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let _ = std::fs::remove_file(&path);
    serde_json::from_str(&text).expect("json")
}

fn saved_tool(file: &mut Value) -> &mut Value {
    file["entities"]
        .as_array_mut()
        .and_then(|es| es.iter_mut().find(|e| e["name"] == "T1"))
        .map(|e| &mut e["tool"])
        .expect("T1 in the file")
}

/// The loader's refusal of the file with T1's tool definition edited.
fn refusal(edit: impl Fn(&mut Value)) -> String {
    let mut file = saved();
    edit(saved_tool(&mut file));
    match project::open(&new_world(), &file.to_string()) {
        Err(ProjectError::Corrupt(msg)) => msg,
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
}

#[test]
fn a_bad_turning_field_is_refused_by_tool_and_field() {
    let msg = refusal(|t| t["turning"] = json!({ "vc": 0.0, "feed_per_rev": 0.2 }));
    assert!(msg.contains("tool 'T1': turning surface speed 0 m/min is outside 0..2000 m/min"), "{msg}");
    assert!(!msg.contains("ToolDto"), "no debug dump: {msg}");
    let msg = refusal(|t| t["turning"] = json!({ "vc": 150.0, "feed_per_rev": -0.1 }));
    assert!(msg.contains("tool 'T1': turning feed -0.1 mm/rev is outside"), "{msg}");
    let msg = refusal(|t| t["turning"] = json!({ "vc": 150.0, "feed_per_rev": 0.2, "max_rpm": 1.0 }));
    assert!(msg.contains("tool 'T1': spindle speed") && msg.contains("is over the tool's turning max rpm 1"), "{msg}");
}

#[test]
fn a_bad_milling_field_is_refused_by_tool_and_field() {
    let msg = refusal(|t| t["corner_r"] = json!(100.0));
    assert!(msg.contains("tool 'T1': corner radius 100 mm is more than half the"), "{msg}");
    assert!(!msg.contains("ToolDto"), "no debug dump: {msg}");
    let msg = refusal(|t| t["feed"] = json!(0.0));
    assert!(msg.contains("tool 'T1': feed 0 mm/min must be over 0"), "{msg}");
}

#[test]
fn an_oversize_dovetail_corner_does_not_hide_an_independent_tool_error() {
    let mut file = saved();
    let tool = saved_tool(&mut file);
    tool["kind"] = json!("dovetail");
    tool["diameter"] = json!(19.05);
    tool["flute_len"] = json!(9.525);
    tool["shank_d"] = json!(8.0);
    tool["shank_len"] = json!(30.0);
    tool["tip_angle"] = json!(60.0);
    tool["corner_r"] = json!(10.0);
    project::open(&new_world(), &file.to_string()).expect("a dovetail over its corner limit can be repaired");

    saved_tool(&mut file)["flute_len"] = json!(0.0);
    match project::open(&new_world(), &file.to_string()) {
        Err(ProjectError::Corrupt(msg)) => {
            assert!(msg.contains("tool 'T1': flute length 0 mm must be over 0"), "{msg}");
        }
        other => panic!("expected a Corrupt refusal, got {other:?}"),
    }
}

#[test]
fn a_dovetail_with_a_wide_neck_opens_held_for_its_rounded_head() {
    let mut file = saved();
    let tool = saved_tool(&mut file);
    tool["kind"] = json!("dovetail");
    tool["diameter"] = json!(20.0);
    tool["flute_len"] = json!(4.0);
    tool["shank_d"] = json!(16.0);
    tool["shank_len"] = json!(30.0);
    tool["tip_angle"] = json!(60.0);
    tool["corner_r"] = json!(3.0);

    let world = new_world();
    let notes = project::open_noted(&world, &file.to_string()).expect("a repairable dovetail opens");
    assert!(notes.iter().any(|note| {
        note.contains("Tool 'T1' is held")
            && note.contains("3 mm corner radius reaches 4.500 mm up its 60 degree flank, over its 4 mm head height")
    }), "{notes:?}");

    let reopened: Value = serde_json::from_str(&project::save_text(&world).expect("save opened project"))
        .expect("saved project JSON");
    let stored = reopened["entities"].as_array().expect("entities").iter()
        .find(|entity| entity["name"] == "T1").expect("T1")["tool"].clone();
    for (field, expected) in [
        ("diameter", json!(20.0)),
        ("flute_len", json!(4.0)),
        ("shank_d", json!(16.0)),
        ("shank_len", json!(30.0)),
        ("tip_angle", json!(60.0)),
        ("corner_r", json!(3.0)),
    ] {
        assert_eq!(stored[field], expected, "{field}");
    }
}

#[test]
fn a_dovetail_with_a_neck_over_its_rounded_profile_is_refused() {
    let mut file = saved();
    let tool = saved_tool(&mut file);
    tool["kind"] = json!("dovetail");
    tool["diameter"] = json!(20.0);
    tool["flute_len"] = json!(4.0);
    tool["shank_d"] = json!(19.8);
    tool["shank_len"] = json!(30.0);
    tool["tip_angle"] = json!(60.0);
    tool["corner_r"] = json!(3.0);

    match project::open(&new_world(), &file.to_string()) {
        Err(ProjectError::Corrupt(msg)) => {
            assert!(msg.contains("19.657 mm at 4 mm height") && msg.contains("under its 19.8 mm neck"), "{msg}");
        }
        other => panic!("expected a Corrupt refusal for the stored neck, got {other:?}"),
    }
}

#[test]
fn an_oversize_dovetail_corner_does_not_hide_a_narrow_head_at_the_neck() {
    let msg = refusal(|tool| {
        tool["kind"] = json!("dovetail");
        tool["diameter"] = json!(20.0);
        tool["flute_len"] = json!(2.0);
        tool["shank_d"] = json!(19.0);
        tool["shank_len"] = json!(30.0);
        tool["tip_angle"] = json!(60.0);
        tool["corner_r"] = json!(12.0);
    });

    assert!(msg.contains("tool 'T1':"), "{msg}");
    assert!(msg.contains("under its 19 mm neck"), "{msg}");
}

#[test]
fn a_finite_oversize_dovetail_corner_uses_the_strict_diameter_limit() {
    let mut file = saved();
    let tool = saved_tool(&mut file);
    tool["kind"] = json!("dovetail");
    tool["diameter"] = json!(20.0);
    tool["flute_len"] = json!(1e160);
    tool["shank_d"] = json!(16.0);
    tool["shank_len"] = json!(30.0);
    tool["tip_angle"] = json!(60.0);
    tool["corner_r"] = json!(1e160);

    let notes = project::open_noted(&new_world(), &file.to_string()).expect("a repairable finite corner opens held");
    assert!(notes.iter().any(|note| {
        note.contains("Tool 'T1' is held")
            && note.contains("corner radius")
            && note.contains("is more than half the 20 mm diameter")
    }), "{notes:?}");
}
