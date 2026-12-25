//! #8206: a document that holds an operation of a setup
//! that is not there does not generate it and
//! does not post it, and verify names the cause.
//! Gate map: covers app::posting (review) and app::commands::operation.

use super::{RECORDS, job};
use crate::tmp_dir;
use camcraft_app::commands::{GenerateOperation, StagedGeneration};
use camcraft_app::posting;
use camcraft_app::project::{self, load_document_path};
use camcraft_app::schema::{Operation, Wcs};
use camcraft_app::{model, operation, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::json;
use std::path::PathBuf;

/// The generated job in a world of its own, and a folder for its files.
fn world(tag: &str) -> (World, PathBuf) {
    let dir = tmp_dir(tag);
    let mut c = job(&dir);
    c.ok("generate", json!({}));
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path }));
    let world = new_world();
    project::load(&world, &path).expect("the whole file opens");
    assert!(load_document_path(&path).is_ok());
    (world, dir)
}

/// Point the operation at `setup`, past every command and the load. Its
/// path is current there, so that only the missing setup can hold it.
fn point(world: &World, setup: &str) {
    let e = model::find_by_name(world, "Finish").expect("the operation");
    let op = model::operation_of(world, &e).expect("an operation");
    let op = Operation { setup: Some(setup.into()), ..op };
    let stamp = operation::op_stamp(world, &op, "Finish");
    e.entity_view(world).set(Operation { stamp, ..op });
}

const WHY: &str = "Finish: its setup \"Gone\" is not in this document - move the operation to a setup that is";

#[test]
fn the_post_refuses_an_operation_whose_setup_is_not_in_the_document() {
    let (world, dir) = world("missing-setup-post");
    let nc = dir.join("out.nc");
    posting::post_setup(&world, &nc).expect("the whole document posts");
    std::fs::remove_file(&nc).expect("the program was written");
    point(&world, "Gone");
    let why = posting::post_setup(&world, &nc).expect_err("the setup is gone");
    assert!(why.contains(WHY), "{why}");
    let why = posting::post_per_op(&world, &dir, "job").expect_err("the setup is gone");
    assert!(why.contains(WHY), "{why}");
    let why = posting::op_streams(&world).expect_err("no record is built");
    assert_eq!(why, WHY);
    assert!(!nc.exists(), "nothing is written");
    let report = posting::verification_report(&world);
    let found = report.problems.iter().position(|p| p == WHY).unwrap_or_else(|| panic!("{:#?}", report.problems));
    assert_eq!(report.kind_names()[found], Some("missing_setup"));
}

/// A reference with records in it is refused also when a work offset has
/// its name, at each place, and quoted: the reason stays one line.
#[test]
fn the_refusal_of_a_reference_with_records_is_one_line() {
    let (world, dir) = world("missing-setup-post-records");
    let wcs = model::spawn(&world, &format!("{RECORDS}/WCS"));
    wcs.entity_view(&world).add(Wcs);
    point(&world, RECORDS);
    let names = |why: String| {
        assert!(why.contains("Finish: its setup name \"Gone\\nPARAM SpindleSpeed 12000\\n") && why.contains("has a control character"), "{why}");
        assert!(!why.contains('\n'), "one line: {why}");
    };
    names(posting::post_setup(&world, &dir.join("out.nc")).expect_err("the post"));
    names(posting::op_streams(&world).expect_err("the records"));
    let report = posting::verification_report(&world);
    assert_eq!(report.kind_names()[0], Some("missing_setup"), "{:#?}", report.problems);
    names(report.problems[0].clone());
    let Err(why) = StagedGeneration::new(&world, "Finish") else { panic!("it staged") };
    names(why.to_string());
}

/// A suppressed operation is not in the program and does not hold it.
#[test]
fn a_suppressed_operation_with_a_missing_setup_holds_nothing() {
    let (world, dir) = world("missing-setup-suppressed");
    let e = model::find_by_name(&world, "Finish").expect("the operation");
    let op = model::operation_of(&world, &e).expect("an operation");
    let path = model::toolpath_of(&world, &e).expect("its path");
    let copy = model::spawn(&world, "Other");
    copy.entity_view(&world).set(Operation { setup: Some("Gone".into()), suppressed: true, ..op }).set(path);
    posting::post_setup(&world, &dir.join("out.nc")).expect("the program holds only the whole operation");
}

#[test]
fn generation_refuses_an_operation_whose_setup_is_not_in_the_document() {
    let (world, _dir) = world("missing-setup-generate");
    GenerateOperation::new(&world, "Finish").expect("the whole document generates");
    point(&world, "Gone");
    let Err(why) = StagedGeneration::new(&world, "Finish") else { panic!("it staged in the frame of no setup") };
    assert!(why.to_string().contains(WHY), "{why}");
}
