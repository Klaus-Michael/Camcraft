//! #4480: a failed generation is a record on its operation. It reads
//! `Failed` with its reason while the inputs keep the stamp that the failed
//! run read; it goes through undo and redo, save and load; a successful
//! generation removes it; the post refuses the old cache; a file without
//! the record loads as before. The review of 878a212 (blockers B1-B3,
//! findings F1, F4, F5): a refused cache never becomes postable again
//! through the generic Delete and its undo, a second refusal and an
//! input edit back, a success staged before a redo of the refusal, or a
//! reader that does not know the record.
//! Provenance: our own tests (design note of #4480).
//!
//! Gate map: covers app::commands (RecordGenerationFailure,
//! GenerateOperation, StagedGeneration, DeleteOperation, DeleteEntity,
//! RenameTool, SetStock), app::operation (failure, stamp), app::posting,
//! app::project (wire, apply, failure_dto).

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, DeleteEntity, DeleteOperation, EditOperationParams, GenerateOperation,
    History, RecordGenerationFailure, RenameTool, SetStock, StagedGeneration,
};
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const WHY: &str = "Face1: the test refuses it";

// #6442: the field that a refusal names rides the stored record.
#[path = "gen_failure_field.rs"]
mod gen_failure_field;

fn face(stepover: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Stock, a tool and a generated face op, then a refused generation of it.
fn failed_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let op = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(3.0));
    h.execute(&world, op.expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    assert_eq!(status(&world), OpStatus::Ok);
    let err = CommandError::MachiningAt { msg: WHY.into(), at: Point3::new(1.0, 2.0, 3.0) };
    h.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    (world, h)
}

fn status(world: &World) -> OpStatus {
    let e = model::find_by_name(world, "Face1").expect("op");
    operation::status_of(world, &e)
}

fn failure(world: &World) -> Option<operation::GenFailure> {
    let e = model::find_by_name(world, "Face1").expect("op");
    operation::failure_of(world, &e)
}

fn moves(world: &World) -> usize {
    let e = model::find_by_name(world, "Face1").expect("op");
    model::toolpath_of(world, &e).map_or(0, |t| t.path.moves.len())
}

#[test]
fn a_failed_generation_reads_failed_with_its_reason_and_keeps_the_old_cache() {
    let (world, _h) = failed_world();
    assert_eq!(status(&world), OpStatus::Failed);
    let f = failure(&world).expect("the record");
    assert_eq!(f.message, WHY, "the reason without the generic prefix");
    assert_eq!(f.at, Some([1.0, 2.0, 3.0]));
    assert!(moves(&world) > 0, "the old cache stays for reference");
}

#[test]
fn the_post_refuses_a_failed_operation_by_its_reason() {
    let (world, _h) = failed_world();
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let message = posting::post_setup_unwritten(&world).expect_err("the old cache of a failed op never posts");
    assert!(message.contains("Face1: its last generation failed") && message.contains(WHY), "{message}");
}

#[test]
fn an_input_edit_ends_the_record_and_its_undo_brings_it_back() {
    let (world, mut h) = failed_world();
    h.execute(&world, EditOperationParams::new(&world, "Face1", face(2.5)).expect("edit"));
    assert_eq!(status(&world), OpStatus::Stale, "the record is about other inputs");
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed, "the same inputs again: the record applies");
}

#[test]
fn undo_and_redo_of_the_record_are_one_step() {
    let (world, mut h) = failed_world();
    assert!(h.undo(&world));
    assert_eq!((status(&world), failure(&world)), (OpStatus::Ok, None));
    assert!(h.redo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
    assert_eq!(failure(&world).map(|f| f.message), Some(WHY.to_owned()));
}

#[test]
fn the_same_failure_again_is_no_new_undo_step() {
    let (world, _h) = failed_world();
    let err = CommandError::MachiningAt { msg: WHY.into(), at: Point3::new(1.0, 2.0, 3.0) };
    assert!(RecordGenerationFailure::new(&world, "Face1", &err).is_err());
}

#[test]
fn a_successful_generation_removes_the_record_and_its_undo_restores_it() {
    let (world, mut h) = failed_world();
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    assert_eq!((status(&world), failure(&world)), (OpStatus::Ok, None));
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
}

#[test]
fn undo_of_a_delete_brings_the_record_back() {
    let (world, mut h) = failed_world();
    h.execute(&world, DeleteOperation::new(&world, "Face1").expect("delete"));
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
}

#[test]
fn save_and_load_keep_the_record_byte_for_byte() {
    let (world, _h) = failed_world();
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"failure\""), "the record is in the file");
    let loaded = new_world();
    project::open(&loaded, &text).expect("load");
    assert_eq!(status(&loaded), OpStatus::Failed);
    assert_eq!(failure(&loaded), failure(&world));
    assert_eq!(project::save_text(&loaded).expect("resave"), text, "byte-identical round trip");
}

#[test]
fn a_file_without_the_record_loads_as_before_and_writes_no_key() {
    let (world, mut h) = failed_world();
    assert!(h.undo(&world), "back to the file of before #4480: no record");
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("\"failure\""), "no record, no key");
    let loaded = new_world();
    project::open(&loaded, &text).expect("an older file loads");
    assert_eq!((status(&loaded), failure(&loaded)), (OpStatus::Ok, None));
}

#[test]
fn a_failure_spot_that_is_not_finite_is_refused_on_load() {
    let bad = project::FailureDto { stamp: 1, message: WHY.into(), at: Some([f64::NAN, 0.0, 0.0]), ahead: false, field: None };
    assert!(bad.to_failure("Face1").is_err());
    let good = project::FailureDto { at: Some([1.0, 2.0, 3.0]), ..bad };
    assert_eq!(good.to_failure("Face1").map(|f| f.at).ok(), Some(Some([1.0, 2.0, 3.0])));
}

/// The refusal of a Haas post of the whole program.
fn post_refusal(world: &World) -> String {
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    match posting::post_setup_unwritten(world) {
        Err(m) => m,
        Ok(_) => panic!("the refused cache posted"),
    }
}

fn set_stock(world: &World, h: &mut History, dx: f64) {
    let stock = SetStock::new(world, StockShape::Box { dx, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(world, stock.expect("stock"));
}

fn refuse(world: &World, h: &mut History, msg: &str) {
    let err = CommandError::Machining(msg.into());
    h.execute(world, RecordGenerationFailure::new(world, "Face1", &err).expect("record"));
}

/// B1: the Browser selects an operation, so Del runs the generic
/// `DeleteEntity`; its undo brings the record back with the operation.
#[test]
fn the_generic_delete_and_its_undo_keep_the_record_and_the_post_refusal() {
    let (world, mut h) = failed_world();
    h.execute(&world, DeleteEntity::new(&world, "Face1").expect("delete"));
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
    assert_eq!(failure(&world).map(|f| f.message), Some(WHY.to_owned()));
    let m = post_refusal(&world);
    assert!(m.contains("Face1: its last generation failed") && m.contains(WHY), "{m}");
    assert!(h.redo(&world) && h.undo(&world), "delete again, and undo again");
    assert_eq!(status(&world), OpStatus::Failed);
}

/// B2: a second refusal for other inputs replaces the first record; an
/// edit back to the inputs of the old cache must not make it current.
#[test]
fn a_second_refusal_and_an_edit_back_never_make_the_old_cache_current() {
    let (world, mut h) = failed_world(); // generated at 60 mm, refused at 60 mm
    set_stock(&world, &mut h, 61.0);
    refuse(&world, &mut h, "Face1: refused at 61");
    assert_eq!(status(&world), OpStatus::Failed);
    set_stock(&world, &mut h, 60.0);
    assert_eq!(status(&world), OpStatus::Stale, "the old cache is from before both refusals");
    assert!(post_refusal(&world).contains("Face1"));
    // Save and load: the same.
    let text = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &text).expect("load");
    assert_eq!(status(&loaded), OpStatus::Stale);
    assert!(post_refusal(&loaded).contains("Face1"));
    // Undo walks back through each state; only the undo of the first
    // refusal makes the old cache current again.
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed, "61 mm: the second record");
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Stale, "61 mm, the first record is for 60 mm");
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed, "60 mm: the first record");
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Ok, "the refusal undone: the cache is current");
    for _ in 0..4 {
        assert!(h.redo(&world));
    }
    assert_eq!(status(&world), OpStatus::Stale);
    assert!(post_refusal(&world).contains("Face1"));
}

/// B3: a refusal is undone, a generation is staged, the refusal is redone
/// while the run is out; the success that lands then is not current (the
/// worker discards it), so no undo of it can bring back the wrong state.
#[test]
fn a_success_staged_before_a_redo_of_the_refusal_is_not_current() {
    let (world, mut h) = failed_world();
    assert!(h.undo(&world));
    let staged = StagedGeneration::new(&world, "Face1").expect("stage");
    assert!(h.redo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
    let landed = staged.finish().expect("the run succeeds");
    assert!(!landed.still_current(&world), "the refusal came back while it ran");
}

/// B3 without a cache: the success stamp does not move (there is none),
/// so only the record tells the staged success that it is not current.
#[test]
fn a_success_staged_before_a_redo_of_a_first_refusal_is_not_current() {
    let world = new_world();
    let mut h = History::default();
    set_stock(&world, &mut h, 60.0);
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let op = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(3.0));
    h.execute(&world, op.expect("op"));
    refuse(&world, &mut h, WHY);
    assert_eq!(status(&world), OpStatus::Failed);
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Never);
    let staged = StagedGeneration::new(&world, "Face1").expect("stage");
    assert!(h.redo(&world));
    let landed = staged.finish().expect("the run succeeds");
    assert!(!landed.still_current(&world), "the record came back while it ran");
}

/// F1: a reader from before #4480 ignores the `failure` key. The record
/// cleared the success stamp, so that reader reads the old cache as
/// Stale and its post refuses it (no `PROJECT_VERSION` step).
#[test]
fn a_reader_without_the_record_reads_the_refused_cache_as_stale() {
    let (world, _h) = failed_world();
    let text = project::save_text(&world).expect("save");
    let mut file: serde_json::Value = serde_json::from_str(&text).expect("a JSON project");
    let mut ops_with_record = 0;
    strip_failure(&mut file, &mut ops_with_record);
    assert_eq!(ops_with_record, 1, "Face1 carried the record");
    // The current reader without the key IS the old reading: status_of
    // without a record is the code of before #4480.
    let old = new_world();
    project::open(&old, &serde_json::to_string(&file).expect("text")).expect("the old reading loads");
    assert_eq!((status(&old), failure(&old)), (OpStatus::Stale, None));
    assert!(moves(&old) > 0, "the cache is there");
    let m = post_refusal(&old);
    assert!(m.contains("Face1: inputs moved since generation"), "{m}");
}

/// Remove each `failure` key (as a reader that does not know it); an
/// object that had one has no success `stamp` key.
fn strip_failure(v: &mut serde_json::Value, found: &mut usize) {
    match v {
        serde_json::Value::Object(map) => {
            if map.remove("failure").is_some() {
                *found += 1;
                assert!(map.get("stamp").is_none(), "a refused cache carries no success stamp: {map:?}");
            }
            for child in map.values_mut() {
                strip_failure(child, found);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                strip_failure(child, found);
            }
        }
        _ => {}
    }
}

/// F4: inputs that cannot be stamped (the stock is gone) all compare
/// equal, so no record is kept for them; an edit then never reads Failed.
#[test]
fn incomplete_inputs_record_no_failure() {
    let world = new_world();
    let mut h = History::default();
    set_stock(&world, &mut h, 60.0);
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let op = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(3.0));
    h.execute(&world, op.expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    h.execute(&world, DeleteEntity::new(&world, camcraft_app::schema::STOCK_NAME).expect("delete the stock"));
    let err = match GenerateOperation::new(&world, "Face1") {
        Err(e) => e,
        Ok(_) => panic!("no stock, no generation"),
    };
    assert!(RecordGenerationFailure::new(&world, "Face1", &err).is_err(), "no record for incomplete inputs");
    h.execute(&world, EditOperationParams::new(&world, "Face1", face(2.5)).expect("edit"));
    assert_ne!(status(&world), OpStatus::Failed);
    assert_ne!(status(&world), OpStatus::Ok);
    // A file record without the stamp of its inputs is refused.
    let no_stamp = serde_json::from_str::<project::FailureDto>(r#"{"message":"x"}"#);
    assert!(no_stamp.is_err(), "a record always names its inputs");
}

/// F5: a public refusal with a spot that is not a finite point: the
/// record keeps the reason without the spot, so the file loads again.
#[test]
fn a_refusal_spot_that_is_not_finite_is_dropped_and_the_file_loads() {
    let (world, mut h) = failed_world();
    set_stock(&world, &mut h, 61.0);
    let err = CommandError::MachiningAt { msg: WHY.into(), at: Point3::new(f64::NAN, 2.0, f64::INFINITY) };
    h.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    assert_eq!(failure(&world).map(|f| f.at), Some(None));
    let text = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &text).expect("the file loads again");
    assert_eq!(status(&loaded), OpStatus::Failed);
    assert_eq!(failure(&loaded), failure(&world));
}

/// Probe: a tool rename is no input change, so a failed operation stays
/// Failed (and an undo of the rename too).
#[test]
fn a_tool_rename_keeps_the_failed_state() {
    let (world, mut h) = failed_world();
    h.execute(&world, RenameTool::new(&world, "EM-0400-2FL", "T4").expect("rename"));
    assert_eq!(status(&world), OpStatus::Failed);
    assert!(post_refusal(&world).contains(WHY));
    assert!(h.undo(&world));
    assert_eq!(status(&world), OpStatus::Failed);
}

/// Probe: the generic delete, a save and a load in between, then the
/// success that ends the record; its undo brings the record back.
#[test]
fn a_loaded_failed_operation_generates_and_its_undo_is_failed_again() {
    let (world, _h) = failed_world();
    let text = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &text).expect("load");
    let mut h = History::default();
    h.execute(&loaded, GenerateOperation::new(&loaded, "Face1").expect("generate"));
    assert_eq!((status(&loaded), failure(&loaded)), (OpStatus::Ok, None));
    assert!(h.undo(&loaded));
    assert_eq!(status(&loaded), OpStatus::Failed);
    assert!(post_refusal(&loaded).contains(WHY));
}
