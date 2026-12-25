//! Document-open regressions for #978, through the real MCP/script doors.
//! Gate map (#4691): covers app::project, app::operation and app::posting;
//! #6881 adds app::project::document_io.
//! Provenance: the documented replacement contract and our own fixtures.

#[path = "../undercut_support/mod.rs"]
mod undercut_support;
// #6881: the app's one open and save, called directly.
mod document_io;

mod new_document;
// #8206: a row that names a setup the file does not hold.
mod missing_setup;

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};
use std::path::Path;

fn face_job(dir: &Path) -> Client {
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    let imported = c.ok("import_model", json!({"path": stl}));
    assert_eq!(imported["facets"], json!(12));
    c.ok("set_stock", json!({"box": {"dx": 60.0, "dy": 60.0, "dz": 20.0}}));
    c.ok("add_tool", json!({"catalog": "EM-0400-2FL"}));
    c.ok("add_operation", json!({"kind": "Face", "tool": "EM-0400-2FL"}));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"].as_array().expect("generated list").len(), 1);
    assert_eq!(generated["generated"][0]["status"], json!("ok"));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"].as_array().expect("operations").len(), 1);
    assert_eq!(job["operations"][0]["key"], json!("Face1"));
    assert_eq!(job["operations"][0]["status"], json!("ok"));
    assert_eq!(job["can_undo"], json!(true));
    c
}

fn post(c: &mut Client, path: &Path) -> String {
    let posted = c.ok("post", json!({"output": path, "post": "Fanuc"}));
    assert_eq!(posted["ops"], json!(1));
    let text = std::fs::read_to_string(path).expect("posted NC");
    // Fanuc's onSection emits this preamble exactly once per section.
    assert_eq!(text.matches("G90 G17 G94 G54 G40 G49 G80").count(), 1, "{text}");
    text
}

fn read_project(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("project file")).expect("project JSON")
}

#[test]
fn opening_a_saved_job_replaces_operations_and_posts_each_section_once() {
    let dir = tmp_dir("open-replaces");
    let mut c = face_job(&dir);
    let path = dir.join("job.camproj");
    let nc = dir.join("job.nc");
    let before = post(&mut c, &nc);
    c.ok("save_project", json!({"path": path}));
    let saved = read_project(&path);
    let file_ops: Vec<_> = saved["entities"].as_array().expect("entities").iter()
        .filter(|e| e["kind"] == json!("operation")).collect();
    assert_eq!(file_ops.len(), 1, "the file itself has only one operation");
    assert!(file_ops[0]["operation"]["cache"].is_object(), "a generated Face was saved");

    for _ in 0..2 {
        assert_eq!(c.ok("get_job", json!({}))["operations"].as_array().expect("live operations").len(), 1,
            "open is exercised over a non-empty document, including a repeated open");
        let opened = c.ok("open_project", json!({"path": path}));
        assert_eq!(opened["operations"].as_array().expect("opened operations").len(), 1, "{opened}");
        let job = c.ok("get_job", json!({}));
        assert_eq!(job["operations"].as_array().expect("job operations").len(), 1, "{job}");
        assert_eq!(job["operations"][0]["key"], json!("Face1"));
        assert_eq!(job["operations"][0]["status"], json!("ok"));
        assert_eq!(job["can_undo"], json!(false));
        assert_eq!(job["can_redo"], json!(false));
        c.refused("undo", json!({}));
        c.refused("redo", json!({}));
        assert_eq!(post(&mut c, &nc), before, "the program is not cut twice");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn opening_an_empty_project_removes_the_old_document_and_redo() {
    let dir = tmp_dir("open-empty");
    let path = dir.join("empty.camproj");
    let mut empty = Client::new();
    empty.ok("save_project", json!({"path": path}));
    let expected = empty.ok("get_job", json!({}));
    let saved = read_project(&path);
    let mut c = face_job(&dir);
    c.ok("edit_operation", json!({"name": "Face1", "params": {"feed": 900.0}}));
    c.ok("undo", json!({}));
    let old = c.ok("get_job", json!({}));
    assert_eq!(old["can_undo"], json!(true));
    assert_eq!(old["can_redo"], json!(true));
    assert!(!old["models"].as_array().expect("old models").is_empty());
    assert!(!old["tools"].as_array().expect("old tools").is_empty());

    c.ok("open_project", json!({"path": path}));
    assert_eq!(c.ok("get_job", json!({})), expected);
    c.refused("undo", json!({}));
    c.refused("redo", json!({}));
    c.ok("save_project", json!({}));
    assert_eq!(read_project(&path), saved, "no old entities or document settings survive");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_open_preserves_the_document_history_and_save_destination() {
    let dir = tmp_dir("open-failed");
    let mut c = face_job(&dir);
    let path = dir.join("current.camproj");
    let nc = dir.join("current.nc");
    let before_nc = post(&mut c, &nc);
    c.ok("edit_operation", json!({"name": "Face1", "params": {"feed": 900.0}}));
    c.ok("undo", json!({}));
    c.ok("save_project", json!({"path": path}));
    let before = c.ok("get_job", json!({}));
    assert_eq!(before["can_undo"], json!(true));
    assert_eq!(before["can_redo"], json!(true));
    let saved = read_project(&path);
    let malformed = dir.join("malformed.camproj");
    std::fs::write(&malformed, "{not JSON").expect("bad JSON fixture");
    let future = dir.join("future.camproj");
    let mut bad = saved.clone();
    bad["version"] = json!(999999);
    std::fs::write(&future, bad.to_string()).expect("future fixture");
    let invalid = dir.join("invalid.camproj");
    bad = saved.clone();
    bad["units"] = json!("nonsense");
    std::fs::write(&invalid, bad.to_string()).expect("invalid fixture");

    for bad_path in [dir.join("missing.camproj"), malformed, future, invalid] {
        let reason = c.refused("open_project", json!({"path": bad_path}));
        assert!(reason.starts_with("open_project:"), "{reason}");
        assert_eq!(c.ok("get_job", json!({})), before, "failed open: {}", bad_path.display());
        assert_eq!(post(&mut c, &nc), before_nc);
        c.ok("save_project", json!({}));
        assert_eq!(read_project(&path), saved, "bare save still targets the old document");
    }
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["params"]["face"]["feed"], json!(900.0));
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({})), before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn script_load_replaces_the_document_and_forgets_the_previous_post() {
    let dir = tmp_dir("script-open");
    let path = dir.join("job.camproj");
    let nc = dir.join("job.nc");
    face_job(&dir).ok("save_project", json!({"path": path}));
    let out = camcraft_app::script::run(&format!(
        "cam.load({path}); cam.post({{to: {nc}, cps: 'Fanuc'}}); \
         var previous = cam.report().posted; cam.load({path}); \
         ({{previous: previous, report: cam.report()}})",
        path = json!(path), nc = json!(nc),
    ));
    assert!(out.ok, "{:?}", out.errors);
    assert_eq!(out.result["previous"], json!(nc));
    assert_eq!(out.result["report"]["posted"], Value::Null);
    assert_eq!(out.result["report"]["document"], json!(path));
    assert_eq!(out.result["report"]["operations"].as_array().expect("script operations").len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_saved_dovetail_with_an_impossible_corner_opens_without_changing_its_dimensions() {
    let dir = tmp_dir("open-legacy-dovetail");
    let path = dir.join("job.camproj");
    let stl = dir.join("dove.stl");
    undercut_support::write_dovetail_slot_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    let job = c.ok("get_job", json!({}));
    let mut definition = job["tools"][0]["definition"].clone();
    for (key, value) in [
        ("kind", json!("dovetail")),
        ("diameter", json!(19.05)),
        ("corner_r", json!(0.0)),
        ("tip_angle", json!(60.0)),
        ("flute_len", json!(9.525)),
        ("shank_d", json!(8.0)),
        ("shank_len", json!(30.0)),
        ("rpm", json!(1500.0)),
        ("feed", json!(120.0)),
    ] {
        definition[key] = value;
    }
    definition.as_object_mut().expect("tool definition").remove("cutting_data");
    c.ok("add_tool", json!({ "name": "DT-1905", "definition": definition, "holder": "none" }));
    c.ok("add_operation", json!({
        "kind": "Slot", "tool": "EM-0600-4FL", "source": "dove", "name": "Neck",
        "params": {
            "a": [-30.0, 0.0], "b": [30.0, 0.0], "width": 13.6, "clearance_z": 30.0,
            "top_z": 20.0, "bottom_z": 14.0, "stepdown": 3.0, "stepover": 2.0
        }
    }));
    c.ok("add_operation", json!({
        "kind": "Slot Undercut", "tool": "DT-1905", "source": "dove", "name": "Undercut",
        "params": {
            "a": [-30.0, 0.0], "b": [30.0, 0.0], "width": 24.0, "run_in": 15.0, "neck_slot": 13.6,
            "clearance_z": 30.0, "retract_z": 25.0, "top_z": 20.0, "bottom_z": 5.0,
            "stepover": 2.0, "feed": 120.0, "plunge_feed": 60.0
        }
    }));
    c.ok("generate", json!({}));
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(true));
    c.ok("save_project", json!({ "path": path }));

    let mut saved = read_project(&path);
    let entities = saved["entities"].as_array_mut().expect("entities");
    assert_eq!(
        entities.iter().filter(|entity| entity["operation"]["cache"].is_object()).count(),
        2,
        "both generated paths are saved"
    );
    // Recreate a saved tool from before the corner-fit check, with the cached paths intact.
    let tool = entities.iter_mut().find(|entity| entity["name"] == "DT-1905").expect("saved dovetail");
    tool["tool"]["flute_len"] = json!(2.0);
    tool["tool"]["corner_r"] = json!(2.0);
    std::fs::write(&path, saved.to_string()).expect("legacy project");

    let names_corner = |text: &str| {
        text.contains("DT-1905") && text.contains("2 mm corner radius") && text.contains("over its 2 mm head height")
    };
    let mut c = Client::new();
    let loaded = c.ok("open_project", json!({ "path": path }));
    assert!(
        loaded["notes"].as_array().expect("open notes").iter()
            .filter_map(Value::as_str).any(names_corner),
        "{loaded}"
    );
    let opened = c.ok("get_job", json!({}));
    let operations = opened["operations"].as_array().expect("operations");
    assert_eq!(operations[0]["name"], json!("Neck"));
    assert_eq!(operations[0]["status"], json!("ok"), "the unrelated path stays current");
    assert_eq!(operations[1]["name"], json!("Undercut"));
    assert_eq!(operations[1]["status"], json!("never"), "the held tool's saved path is discarded");
    let tool = opened["tools"].as_array().expect("tools").iter()
        .find(|tool| tool["name"] == "DT-1905").expect("opened dovetail");
    let definition = &tool["definition"];
    assert_eq!(definition["kind"], json!("dovetail"));
    assert_eq!(definition["diameter"], json!(19.05));
    assert_eq!(definition["tip_angle"], json!(60.0));
    assert_eq!(definition["flute_len"], json!(2.0));
    assert_eq!(definition["corner_r"], json!(2.0));

    let nc = dir.join("job.nc");
    let posted = c.refused("post", json!({ "output": nc, "post": "Fanuc" }));
    assert!(!nc.exists(), "the held tool prevents writing the program");
    let generated = c.refused("generate", json!({ "name": "Undercut" }));
    for refusal in [posted, generated] {
        assert!(refusal.contains("Undercut") && names_corner(&refusal), "{refusal}");
    }

    c.ok("edit_tool", json!({ "name": "DT-1905", "patch": { "corner_r": 0.0, "flute_len": 9.525 } }));
    let repaired = c.ok("generate", json!({ "name": "Undercut" }));
    assert_eq!(repaired["generated"][0]["status"], json!("ok"), "{repaired}");
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(true));
    c.ok("post", json!({ "output": nc, "post": "Fanuc" }));
    assert!(nc.is_file());
    let _ = std::fs::remove_dir_all(dir);
}
