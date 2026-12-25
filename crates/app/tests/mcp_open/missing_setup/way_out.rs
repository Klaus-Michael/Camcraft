//! #8552: the refusal of a row whose setup is not in the document names a
//! step that the user can do, and that step ends the refusal. Before, it
//! said "move the entry (pattern folder, profile) to a setup that is", and
//! no command moves one of these three. An operation does move
//! (`SetOperationSetup`), so its text stays.
//! Gate map: covers app::posting (review), app::program_entry,
//! app::posting_pattern, app::sketch and app::commands::setup_op.
//! Provenance: our own block, our own numbers.

use super::refs::write_plate;
use super::{RECORDS, job, row, saved, write};
use crate::{Client, tmp_dir};
use camcraft_app::commands::{
    Command, DeleteEntity, DxfOptions, EditOperationLinks, ImportDxf, MoveSketch, StagedGeneration,
};
use camcraft_app::operation::SrcRef;
use camcraft_app::{model, posting, project, sketch, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};
use std::path::Path;

const ENTRY: &str = "suppress the entry, or delete it and add it again";
const FOLDER: &str = "delete the pattern folder (its operations stay) and make it again";
const PROFILE: &str = "import or draw the profile again, move it to the place of this one, \
    select it in each operation that uses this one, then delete this one";

/// The edited file, open and generated.
fn open(dir: &Path, doc: &Value) -> Client {
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(dir, "edited.camproj", doc) }));
    c.ok("generate", json!({ "name": "Finish" }));
    c
}

/// The post refuses, and its text ends `why` with the step `step`. The text
/// names no move: no command does one for these rows.
fn refused(c: &mut Client, dir: &Path, why: &str, step: &str) {
    let text = c.refused("post", json!({ "output": dir.join("out.nc"), "post": "Grbl 1.1" }));
    assert!(text.contains(&format!("{why} - {step}")), "{text}");
    assert!(!text.contains("move the"), "{text}");
}

fn posts(c: &mut Client, dir: &Path) {
    c.ok("post", json!({ "output": dir.join("out.nc"), "post": "Grbl 1.1" }));
}

#[test]
fn a_suppressed_entry_of_a_missing_setup_ends_the_refusal() {
    let dir = tmp_dir("missing-setup-way-entry");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["entry"]["setup"] = json!("Gone");
    let mut c = open(&dir, &doc);
    refused(&mut c, &dir, &format!("{key}: its setup \"Gone\" is not in this document"), ENTRY);
    c.ok("edit_program_entry", json!({ "name": key, "suppressed": true }));
    posts(&mut c, &dir);
}

#[test]
fn a_pattern_folder_of_a_missing_setup_that_is_made_again_ends_the_refusal() {
    let dir = tmp_dir("missing-setup-way-folder");
    let folder = json!({
        "pattern": { "type": "linear", "dir": [1.0, 0.0], "count": 2, "spacing": 10.0 },
        "members": ["Finish"]
    });
    let mut c = job(&dir);
    let made = c.ok("create_pattern_folder", folder.clone());
    let key = made["key"].as_str().expect("the folder key").to_owned();
    let name = made["name"].as_str().expect("the folder label").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["pattern"]["setup"] = json!("Gone");
    let mut c = open(&dir, &doc);
    refused(&mut c, &dir, &format!("{name}: its setup \"Gone\" is not in this document"), FOLDER);
    c.ok("delete_pattern_folder", json!({ "name": key }));
    c.ok("create_pattern_folder", folder);
    posts(&mut c, &dir);
}

/// Generate `Cut` and read its path: each end point, in order.
fn cut(world: &World) -> Vec<[f64; 3]> {
    StagedGeneration::new(world, "Cut").expect("it stages").finish().expect("it generates").apply(world);
    let entity = model::find_by_name(world, "Cut").expect("the operation");
    let path = model::toolpath_of(world, &entity).expect("a toolpath").path;
    assert!(!path.moves.is_empty(), "a path with moves");
    path.moves.iter().map(|m| [m.to.x, m.to.y, m.to.z]).collect()
}

/// The profile was moved and turned, and an operation cuts it. The steps
/// run in the order of the text: until the operation selects the new
/// profile it stays refused, nothing uses the old profile when it goes, and
/// the operation then cuts the place that it cut before.
/// No MCP tool deletes a profile, so this one runs the commands that the
/// window runs.
#[test]
fn a_moved_profile_of_a_missing_setup_that_is_made_again_cuts_the_same_place() {
    let dir = tmp_dir("missing-setup-way-profile");
    let mut c = job(&dir);
    let dxf = write_plate(&dir);
    c.ok("import_dxf", json!({ "path": dxf, "name": "plate" }));
    c.ok("move_dxf_profile", json!({ "name": "plate", "position": [12.0, 7.0], "angle": 30.0 }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0600-4FL", "source": "plate", "name": "Cut" }));
    c.ok("generate", json!({}));
    let mut doc = saved(&mut c, &dir);
    let valid = new_world();
    project::load(&valid, &write(&dir, "valid.camproj", &doc)).expect("the unedited file opens");
    let before = cut(&valid);

    row(&mut doc, "plate")["sketch"]["setup"] = json!("Gone");
    let world = new_world();
    project::load(&world, &write(&dir, "edited.camproj", &doc)).expect("the whole file opens");
    let refusal = format!("plate: its setup \"Gone\" is not in this document - {PROFILE}");
    let still_refused = || {
        let Err(why) = StagedGeneration::new(&world, "Cut") else { panic!("it staged in the frame of no setup") };
        assert!(why.to_string().contains(&refusal), "{why}");
    };
    still_refused();

    let import = ImportDxf::new(&world, None, Path::new(&dxf), &DxfOptions::default()).expect("the drawing imports again");
    let new = import.name().to_owned();
    assert_ne!(new, "plate", "the old profile keeps its name");
    import.apply(&world);
    still_refused();
    MoveSketch::new(&world, &new, 12.0, 7.0, 30.0).expect("the new profile moves").apply(&world);
    EditOperationLinks::new(&world, "Cut", None, Some(SrcRef::Entity(new.clone()))).expect("it takes the new profile").apply(&world);
    let op = model::operation_of(&world, &model::find_by_name(&world, "Cut").expect("the operation")).expect("an operation");
    assert!(matches!(&op.src, SrcRef::Entity(name) if *name == new), "{:?}", op.src);
    // The old profile holds the post until it is deleted: the last step.
    assert_eq!(cut(&world), before, "the same place as before");
    let nc = dir.join("out.nc");
    let why = posting::post_setup(&world, &nc).expect_err("the old profile names a gone setup");
    assert!(why.contains(&refusal), "{why}");
    DeleteEntity::new(&world, "plate").expect("a profile can be deleted").apply(&world);
    assert_eq!(sketch::sketches(&world).len(), 1, "only the new profile is left");
    assert_eq!(cut(&world), before, "the same place as before");
    let left = posting::verification_report(&world).problems;
    assert!(!left.iter().any(|p| p.contains("is not in this document")), "{left:#?}");
}

/// The same steps for a profile that no operation uses end in a post.
#[test]
fn a_profile_of_a_missing_setup_that_is_made_again_ends_the_refusal() {
    let dir = tmp_dir("missing-setup-way-profile-unused");
    let mut c = job(&dir);
    let dxf = write_plate(&dir);
    c.ok("import_dxf", json!({ "path": dxf, "name": "plate" }));
    c.ok("generate", json!({}));
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, "plate")["sketch"]["setup"] = json!("Gone");
    let world = new_world();
    project::load(&world, &write(&dir, "edited.camproj", &doc)).expect("the whole file opens");
    let nc = dir.join("out.nc");
    let why = posting::post_setup(&world, &nc).expect_err("the profile names a gone setup");
    assert!(why.contains(&format!("plate: its setup \"Gone\" is not in this document - {PROFILE}")), "{why}");
    ImportDxf::new(&world, None, Path::new(&dxf), &DxfOptions::default()).expect("the drawing imports again").apply(&world);
    DeleteEntity::new(&world, "plate").expect("a profile can be deleted").apply(&world);
    posting::post_setup(&world, &nc).expect("the new profile is in a setup of the document");
}

/// The other refusal of the same rows, for a name with a control character,
/// names the same steps.
#[test]
fn an_entry_with_records_in_its_setup_name_gets_the_same_step() {
    let dir = tmp_dir("missing-setup-way-records");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["entry"]["setup"] = json!(RECORDS);
    let mut c = open(&dir, &doc);
    refused(&mut c, &dir, "has a control character", ENTRY);
}

/// The guard: the text for an operation says "move", and the move works.
#[test]
fn an_operation_of_a_missing_setup_moves_as_its_refusal_says() {
    let dir = tmp_dir("missing-setup-way-operation");
    let mut doc = saved(&mut job(&dir), &dir);
    row(&mut doc, "Finish")["operation"]["setup"] = json!("Gone");
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(&dir, "edited.camproj", &doc) }));
    let why = c.refused("generate", json!({ "name": "Finish" }));
    assert!(why.contains("is not in this document - move the operation to a setup that is"), "{why}");
    c.ok("set_operation_setup", json!({ "operation": "Finish", "setup": "Top" }));
    c.ok("generate", json!({ "name": "Finish" }));
    posts(&mut c, &dir);
}
