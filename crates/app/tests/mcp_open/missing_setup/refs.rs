//! #8206 point 2: a Pause / Home entry, a pattern folder or a DXF profile
//! that names a setup the document does not hold is refused by name at the
//! doors that read it - an entry and a folder at the post (and the
//! verification gate), a profile at the generation of the operation that
//! cuts it and at the post. Before, an entry folded into a real operation's
//! gap and posted, a folder refused only through its member mismatch (the
//! wrong cause), and a profile read a stale frame without a word.
//! The #342 exemption is the operation's own zero: these three have no
//! frame of their own, so a gone setup that owns a work offset still
//! refuses them.
//! Gate map: covers app::program_entry, app::posting_pattern, app::sketch,
//! app::posting (review) and app::commands::operation (generate).
//! Provenance: our own block, our own numbers; the DXF text is hand-built
//! from Autodesk's public ASCII DXF group conventions.

use super::{RECORDS, job, open_and_post, row, saved, write};
use crate::tmp_dir;
use camcraft_app::commands::StagedGeneration;
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::{self, ProgramEntry};
use camcraft_app::{model, world::new_world};
use serde_json::json;

/// A 4 x 2 rectangle on the `cut` layer, millimetres: the importer's
/// smallest honest drawing.
pub(super) fn write_plate(dir: &std::path::Path) -> String {
    let text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
        0\nSECTION\n2\nENTITIES\n\
        0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n0\n20\n0\n10\n4\n20\n0\n10\n4\n20\n2\n10\n0\n20\n2\n\
        0\nENDSEC\n0\nEOF\n";
    let path = dir.join("plate.dxf");
    std::fs::write(&path, text).expect("write dxf");
    path.display().to_string()
}

/// A Pause entry after Finish, then its setup gone: the post refuses the
/// entry by name instead of folding the pause into Finish's gap.
#[test]
fn a_pause_entry_that_names_a_missing_setup_does_not_post() {
    let dir = tmp_dir("missing-setup-entry-pause");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["entry"]["setup"] = json!("Gone");
    match open_and_post(&dir, &doc) {
        Err(why) => {
            assert!(why.contains(&format!("{key}: its setup \"Gone\" is not in this document")), "{why}");
            assert!(!why.contains('\n'), "one line: {why}");
        }
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi}"),
    }
}

/// The same for a trip home: the home move of a gone context is refused
/// by name too.
#[test]
fn a_home_entry_that_names_a_missing_setup_does_not_post() {
    let dir = tmp_dir("missing-setup-entry-home");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "go-home", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["entry"]["setup"] = json!("Gone");
    match open_and_post(&dir, &doc) {
        Err(why) => {
            assert!(why.contains(&format!("{key}: its setup \"Gone\" is not in this document")), "{why}");
            assert!(!why.contains('\n'), "one line: {why}");
        }
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi}"),
    }
}

/// A pattern folder whose own setup is gone: the refusal names the missing
/// setup, not the member mismatch it used to surface as.
#[test]
fn a_pattern_folder_that_names_a_missing_setup_is_refused_by_name() {
    let dir = tmp_dir("missing-setup-folder");
    let mut c = job(&dir);
    let folder = c.ok("create_pattern_folder", json!({
        "pattern": { "type": "linear", "dir": [1.0, 0.0], "count": 2, "spacing": 10.0 },
        "members": ["Finish"]
    }));
    let key = folder["key"].as_str().expect("the folder key").to_owned();
    let name = folder["name"].as_str().expect("the folder label").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["pattern"]["setup"] = json!("Gone");
    match open_and_post(&dir, &doc) {
        Err(why) => {
            assert!(why.contains(&format!("{name}: its setup \"Gone\" is not in this document")), "{why}");
            assert!(!why.contains('\n'), "one line: {why}");
        }
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi}"),
    }
}

/// A profile of a gone setup that no operation cuts: the post still refuses
/// it by name - the program is not written over a profile of no context.
#[test]
fn a_profile_that_names_a_missing_setup_holds_the_post() {
    let dir = tmp_dir("missing-setup-profile-post");
    let mut c = job(&dir);
    let dxf = write_plate(&dir);
    c.ok("import_dxf", json!({ "path": dxf, "name": "plate" }));
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, "plate")["sketch"]["setup"] = json!("Gone");
    match open_and_post(&dir, &doc) {
        Err(why) => assert!(why.contains("plate: its setup \"Gone\" is not in this document"), "{why}"),
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi} with a profile of no setup"),
    }
}

/// The generation door: an operation that cuts a profile of a gone setup
/// is not generated, and the verification report names the profile.
#[test]
fn generation_refuses_an_operation_that_cuts_a_profile_of_a_missing_setup() {
    let dir = tmp_dir("missing-setup-profile-generate");
    let mut c = job(&dir);
    let dxf = write_plate(&dir);
    c.ok("import_dxf", json!({ "path": dxf, "name": "plate" }));
    // A 2D Pocket cuts with a flat end mill or a bull-nose; the job's ball
    // is neither. The catalog tool is the one the refusal itself names.
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "2D Pocket", "tool": "EM-0600-4FL", "source": "plate", "name": "Cut" }));
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, "plate")["sketch"]["setup"] = json!("Gone");
    let edited = write(&dir, "edited.camproj", &doc);
    let world = new_world();
    project::load(&world, &edited).expect("the whole file opens");
    let Err(why) = StagedGeneration::new(&world, "Cut") else { panic!("it staged in the frame of no setup") };
    assert!(why.to_string().contains("plate: its setup \"Gone\" is not in this document"), "{why}");
    let report = posting::verification_report(&world);
    let found = report
        .problems
        .iter()
        .position(|p| p.contains("plate: its setup \"Gone\""))
        .unwrap_or_else(|| panic!("{:#?}", report.problems));
    assert_eq!(report.kind_names()[found], Some("missing_setup"));
}

/// A setup name with records in it refuses the entry too, in one line, at
/// the same law as the operation's.
#[test]
fn an_entry_with_records_in_its_setup_name_is_refused_in_one_line() {
    let dir = tmp_dir("missing-setup-entry-records");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "optional-stop", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    let mut doc = saved(&mut c, &dir);
    row(&mut doc, &key)["entry"]["setup"] = json!(RECORDS);
    match open_and_post(&dir, &doc) {
        Err(why) => {
            assert!(why.contains(&key) && why.contains("has a control character"), "{why}");
            assert!(!why.contains('\n'), "one line: {why}");
        }
        Ok((lo, hi, _)) => panic!("it posted at Z {lo} to {hi}"),
    }
}

/// #342's exemption is the operation's own zero. An entry has no frame of
/// its own, so a gone setup that still owns a work offset refuses it.
#[test]
fn a_gone_setup_that_owns_a_work_offset_still_refuses_an_entry() {
    let dir = tmp_dir("missing-setup-entry-wcs");
    let mut c = job(&dir);
    let entry = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Finish" }));
    let key = entry["entry"].as_str().expect("the entry key").to_owned();
    // The post reads the toolpaths: without them the refusal is "no
    // toolpath yet", not the entry's missing setup.
    c.ok("generate", json!({}));
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path, "overwrite": true }));
    let world = new_world();
    project::load(&world, &path).expect("the whole file opens");
    let e = model::find_by_name(&world, &key).expect("the entry");
    let entry = camcraft_app::program_entry::entry_of(&world, &e).expect("an entry");
    e.entity_view(&world).set(ProgramEntry { setup: Some("Gone".into()), ..entry });
    let wcs = model::spawn(&world, "Gone/WCS");
    wcs.entity_view(&world).add(schema::Wcs);
    let why = posting::post_setup(&world, &dir.join("out.nc")).expect_err("the entry names a gone setup");
    assert!(why.contains(&format!("{key}: its setup \"Gone\" is not in this document")), "{why}");
}