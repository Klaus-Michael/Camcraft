//! Pins for #8206: an operation that names a setup which the document does
//! not hold is not generated and not posted, and the refusal names it.
//! Before, a project file with such an operation posted in the frame of no
//! setup (15 mm off in Z here), and each line after a line break in the
//! name was read as a record of the post's stream.
//! Guard: the file still opens. A file older than v54 with such an
//! operation opens on purpose (#342, `one_wcs.rs`), and the app then saves
//! it in the current format with the reference in it.
//! Gate map: covers app::posting (review), app::commands::operation and
//! app::project (what opens); #8206 point 2 (refs.rs) adds
//! app::program_entry, app::posting_pattern and app::sketch; verify_door.rs is #8551, verify_post.rs is
//! #8606, and #8552 (way_out.rs) the step that each refusal names.
//! Provenance: our own block, our own numbers.

use crate::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

mod legacy;
mod post_gate;
mod refs;
mod verify_door;
mod verify_post;
mod way_out;

/// The issue's text: a setup that is not there, then records of the post's
/// stream (microns). They posted `G1 X999 Y888 Z-77`.
const RECORDS: &str = "Gone\nPARAM SpindleSpeed 12000\nPARAM ClearancePlane 25\nPARAM RetractPlane 25\nTOOL 1 ball\n\
    SECTION\nRapid 0 0 25000\nRapid 999000 888000 25000\nPlunge 999000 888000 -77000 F1500000\n\
    Rapid 999000 888000 25000\nENDSECTION\nPARAM zz 1";

/// A block with its work zero on the stock top, and one 3D finish whose
/// heights are plain numbers (no reference to the stock).
fn job(dir: &Path) -> Client {
    let stl = dir.join("part.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.ok("select_post", json!({ "post": "Grbl 1.1" }));
    c.ok("import_model", json!({ "path": stl, "name": "part" }));
    c.ok("add_setup", json!({ "name": "Top" }));
    c.ok("fit_stock", json!({ "sides": [0, 0, 0, 0, 0, 0] }));
    c.ok("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let ball = json!({ "kind": "ball_nose", "diameter": 6.0, "corner_r": 3.0, "flutes": 2, "flute_len": 20.0,
        "shank_d": 6.0, "shank_len": 20.0, "rpm": 12000.0, "feed": 1000.0, "material_group": "wood",
        "tool_material": "carbide", "holder_d": 20.0, "holder_len": 25.0 });
    c.ok("add_tool", json!({ "name": "ball", "definition": ball }));
    let params = json!({ "stepover": 5.0, "waterlines": false, "feed": 1000.0, "plunge_feed": 300.0,
        "clearance_z": 25.0, "retract_z": null, "top_z": 0.0, "bottom_z": -2.0 });
    c.ok("add_operation", json!({ "kind": "finish3d", "tool": "ball", "source": "part", "name": "Finish", "params": params }));
    c
}

/// The document's project file.
fn saved(c: &mut Client, dir: &Path) -> Value {
    let path = dir.join("saved.camproj");
    c.ok("save_project", json!({ "path": path, "overwrite": true }));
    serde_json::from_str(&std::fs::read_to_string(&path).expect("the saved file")).expect("project JSON")
}

/// The row `name` of a project file.
fn row<'a>(doc: &'a mut Value, name: &str) -> &'a mut Value {
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut().find(|e| e["name"] == name).unwrap_or_else(|| panic!("no row '{name}'"))
}

fn write(dir: &Path, name: &str, doc: &Value) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, doc.to_string()).expect("write the project");
    path
}

/// Open the file, generate and post it: the lowest and the highest feed Z
/// of the program and its text, or the refusal of the generation or of the
/// post - a #8206 point-2 door (an entry, a folder, a profile) refuses at
/// the post, after a generation that succeeds.
fn open_and_post(dir: &Path, doc: &Value) -> Result<(f64, f64, String), String> {
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(dir, "edited.camproj", doc) }));
    let nc = dir.join("out.nc");
    let (refused, body) = c.call("generate", json!({ "name": "Finish" }));
    if refused {
        c.refused("post", json!({ "output": nc, "post": "Grbl 1.1" }));
        assert!(!nc.exists(), "nothing is written");
        return Err(body.as_str().unwrap_or_default().to_owned());
    }
    let (refused, body) = c.call("post", json!({ "output": nc, "post": "Grbl 1.1" }));
    if refused {
        assert!(!nc.exists(), "nothing is written");
        return Err(body.as_str().unwrap_or_default().to_owned());
    }
    let text = std::fs::read_to_string(&nc).expect("the program");
    let z: Vec<f64> = text
        .lines()
        .filter(|l| l.starts_with("G1"))
        .flat_map(|l| l.split_whitespace().filter_map(|w| w.strip_prefix('Z')?.parse().ok()))
        .collect();
    let range = z.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    Ok((range.0, range.1, text))
}

/// Row 1 of the report: the unedited file posts at the stock top.
#[test]
fn an_operation_in_a_setup_of_the_file_opens_and_posts_in_its_frame() {
    let dir = tmp_dir("missing-setup-valid");
    let doc = saved(&mut job(&dir), &dir);
    let (lo, hi, _) = open_and_post(&dir, &doc).expect("the unedited file opens");
    assert!(lo.abs() < 1e-9 && hi.abs() < 1e-9, "the top of the block is Z0: {lo} to {hi}");
}

/// Row 2: it posted 15 mm (the block's height) too high.
#[test]
fn an_operation_that_names_no_setup_of_the_file_does_not_post() {
    let dir = tmp_dir("missing-setup-gone");
    let mut doc = saved(&mut job(&dir), &dir);
    row(&mut doc, "Finish")["operation"]["setup"] = json!("Gone");
    match open_and_post(&dir, &doc) {
        Err(why) => assert!(why.contains("Finish: its setup \"Gone\" is not in this document"), "{why}"),
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi}"),
    }
}

/// Row 3: the records after the line break posted as moves.
#[test]
fn records_after_a_line_break_in_a_setup_reference_do_not_reach_a_program() {
    let dir = tmp_dir("missing-setup-records");
    let mut doc = saved(&mut job(&dir), &dir);
    row(&mut doc, "Finish")["operation"]["setup"] = json!(RECORDS);
    match open_and_post(&dir, &doc) {
        Err(why) => {
            assert!(why.contains("Finish: its setup name \"Gone\\nPARAM SpindleSpeed 12000\\n"), "{why}");
            assert!(!why.contains('\n'), "the refusal is one line: {why}");
        }
        Ok((lo, hi, text)) => {
            let moves: Vec<&str> = text.lines().filter(|l| l.contains("X999")).collect();
            panic!("it posted at Z {lo} to {hi}, with {moves:?}");
        }
    }
}

fn row_setup(doc: &Value, name: &str, payload: &str) -> String {
    row(&mut doc.clone(), name)[payload]["setup"].as_str().unwrap_or_default().to_owned()
}

/// What the app writes, it opens: an operation holds its setup, so each
/// step of a move, a delete and their undo and redo saves a whole file.
#[test]
fn each_step_of_a_deleted_setup_and_its_undo_saves_a_file_that_opens() {
    let dir = tmp_dir("missing-setup-undo");
    let mut c = job(&dir);
    c.ok("add_setup", json!({ "name": "Back", "datum_from": "Top" }));
    c.ok("set_operation_setup", json!({ "operation": "Finish", "setup": "Back" }));
    let held = c.refused("delete_setup", json!({ "name": "Back" }));
    assert!(held.contains("'Finish' machines in 'Back'"), "{held}");
    let opens = |c: &mut Client, step: &str| {
        let doc = saved(c, &dir);
        let (refused, why) = Client::new().call("open_project", json!({ "path": write(&dir, "step.camproj", &doc) }));
        assert!(!refused, "{step}: {why}");
        row_setup(&doc, "Finish", "operation")
    };
    assert_eq!(opens(&mut c, "moved"), "Back");
    c.ok("set_operation_setup", json!({ "operation": "Finish", "setup": "Top" }));
    c.ok("delete_setup", json!({ "name": "Back" }));
    assert_eq!(opens(&mut c, "deleted"), "Top");
    for (tool, setup) in [("undo", "Top"), ("undo", "Back"), ("undo", "Top"), ("undo", "Top"), ("redo", "Top"), ("redo", "Back"), ("redo", "Top"), ("redo", "Top")] {
        c.ok(tool, json!({}));
        assert_eq!(opens(&mut c, tool), setup, "{tool}");
    }
}

/// `DeleteSetup` does not ask about fixtures, so the app writes this file
/// itself: a refusal would lock the user out of it. It opens as it was.
#[test]
fn a_fixture_of_a_deleted_setup_still_opens_as_the_app_saved_it() {
    let dir = tmp_dir("missing-setup-fixture");
    let mut c = job(&dir);
    let stl = dir.join("clamp.stl");
    write_box_stl(&stl);
    c.ok("import_model", json!({ "path": stl, "name": "clamp" }));
    c.ok("add_setup", json!({ "name": "Back", "datum_from": "Top" }));
    c.ok("add_fixture", json!({ "model": "clamp", "setup": "Back" }));
    c.ok("delete_setup", json!({ "name": "Back" }));
    let doc = saved(&mut c, &dir);
    assert_eq!(row_setup(&doc, "clamp", "fixture"), "Back", "the reference outlives its setup");
    let mut again = Client::new();
    again.ok("open_project", json!({ "path": write(&dir, "fixture.camproj", &doc) }));
    assert_eq!(saved(&mut again, &dir), doc);
}

/// An older file that names a missing setup opens (#342), and a save
/// writes the reference into the current format: that file opens too, and
/// holds the post until the operation is moved into a setup.
#[test]
fn an_older_file_with_a_missing_setup_opens_saves_and_opens_again() {
    let dir = tmp_dir("missing-setup-old");
    let row = |name: &str, kind: &str, payload: Value| {
        json!({ "name": name, "translation": [0.0, 0.0, 0.0], "kind": kind, kind: payload })
    };
    let face = json!({ "stepover": 3.0, "clearance_z": 25.0, "cut_z": 19.5, "feed": 1200.0, "plunge_feed": 300.0, "climb": true });
    let old = json!({ "version": 53, "entities": [
        row("Stock", "stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } })),
        row("Setup1", "setup", json!({ "stock": "Stock", "wcs": ["G54"] })),
        row("F1", "operation", json!({ "tool": "T", "src": "stock", "params": { "face": face }, "setup": "Gone" })),
    ] });
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(&dir, "old.camproj", &old) }));
    let now = saved(&mut c, &dir);
    assert!(now["version"].as_u64() > Some(53), "{}", now["version"]);
    assert_eq!(row_setup(&now, "F1", "operation"), "Gone", "the app wrote the reference");
    let mut again = Client::new();
    again.ok("open_project", json!({ "path": write(&dir, "now.camproj", &now) }));
    let why = again.refused("generate", json!({ "name": "F1" }));
    assert!(why.contains("F1: its setup \"Gone\" is not in this document"), "{why}");
    again.ok("set_operation_setup", json!({ "operation": "F1", "setup": "Setup1" }));
}
