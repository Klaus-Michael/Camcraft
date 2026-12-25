//! #6442: a refusal that names a field of the operation page keeps that
//! field in its record: through the command, undo, save and load. A
//! refusal without a field keeps no key, so older files stay as they were.
//! Provenance: our own tests (design note of #6442).
//!
//! Gate map: covers app::commands (RecordGenerationFailure, CommandError),
//! app::project (failure_dto, wire, apply).

use camcraft_app::commands::{AddTool, CommandError, CreateOperation, GenerateOperation, History, RecordGenerationFailure, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const WHY: &str = "Face1: the side is undecided";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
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

/// A generated face op, then a refusal `err` recorded on it.
fn refused(err: &CommandError) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face()).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    h.execute(&world, RecordGenerationFailure::new(&world, "Face1", err).expect("record"));
    (world, h)
}

fn field_of(world: &World) -> Option<String> {
    let e = model::find_by_name(world, "Face1").expect("op");
    operation::failure_of(world, &e).and_then(|f| f.field).map(|f| f.to_string())
}

#[test]
fn a_field_refusal_stores_its_field_and_an_unnamed_one_stores_none() {
    let named = CommandError::MachiningField { msg: WHY.into(), field: "Side" };
    assert_eq!(named.field(), Some("Side"));
    let (world, _h) = refused(&named);
    assert_eq!(field_of(&world).as_deref(), Some("Side"));
    let (plain, _h) = refused(&CommandError::Machining(WHY.into()));
    assert_eq!(field_of(&plain), None);
}

#[test]
fn the_field_survives_save_and_load_and_undo_removes_it() {
    let (world, mut h) = refused(&CommandError::MachiningField { msg: WHY.into(), field: "Side" });
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"field\""), "the field is in the file");
    let loaded = new_world();
    project::open(&loaded, &text).expect("load");
    assert_eq!(field_of(&loaded).as_deref(), Some("Side"));
    assert_eq!(project::save_text(&loaded).expect("resave"), text, "byte-identical round trip");
    assert!(h.undo(&world));
    assert_eq!(field_of(&world), None, "undo of the record takes the field with it");
}

#[test]
fn a_refusal_without_a_field_writes_no_field_key() {
    let (world, _h) = refused(&CommandError::Machining(WHY.into()));
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"failure\"") && !text.contains("\"field\""), "no field, no key");
}

/// Labels of 0, 1, 64 and 65 bytes: the edges of the one shared check.
const F0: &str = "";
const F1: &str = "x";
const F64: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
const F65: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

#[test]
fn an_empty_or_long_field_is_refused_on_load() {
    assert_eq!((F64.len(), F65.len(), project::FIELD_MAX), (64, 65, 64));
    let dto = |field: &str| project::FailureDto { stamp: 1, message: WHY.into(), at: None, ahead: false, field: Some(field.into()) };
    let kept = |field: &str| dto(field).to_failure("Face1").map(|f| f.field.map(|f| f.to_string()));
    assert!(kept(F0).is_err(), "empty");
    assert!(kept(F65).is_err(), "65 bytes");
    assert_eq!(kept(F1).ok(), Some(Some(F1.to_owned())));
    assert_eq!(kept(F64).ok(), Some(Some(F64.to_owned())));
    assert_eq!(kept("Side").ok(), Some(Some("Side".to_owned())));
}

/// #6442: the command keeps only a label that the loader takes back, so a
/// saved record always opens again. An unusable label is dropped; the
/// refusal itself is still recorded.
#[test]
fn the_command_keeps_only_a_field_that_loads_again() {
    for (field, keeps) in [(F0, false), (F1, true), (F64, true), (F65, false)] {
        let (world, _h) = refused(&CommandError::MachiningField { msg: WHY.into(), field });
        let e = model::find_by_name(&world, "Face1").expect("op");
        assert!(operation::failure_of(&world, &e).is_some(), "{} bytes: the refusal is recorded", field.len());
        assert_eq!(field_of(&world).is_some(), keeps, "{} bytes", field.len());
        let text = project::save_text(&world).expect("save");
        let loaded = new_world();
        assert!(project::open(&loaded, &text).is_ok(), "{} bytes: the saved project opens again", field.len());
        assert_eq!(field_of(&loaded), field_of(&world), "{} bytes", field.len());
    }
}
