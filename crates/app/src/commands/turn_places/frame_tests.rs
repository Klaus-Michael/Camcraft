//! #8412: the origin of a tilted plane is a place of the document. A setup
//! alignment never moves it: not at a move to another setup, not at a paste.
//! A move of the part does.
//! Provenance: our own fixture and the frame rule of `turn_places`.

use flecs_ecs::prelude::World;

use super::Places;
use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, MoveModel, SetOperationSetup, SetStock};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::{OpParams, OpType, SrcRef, Tilt, seed_params};
use crate::schema::{Location, Operation};
use crate::stock::StockShape;

const TOOL: &str = "EM-0400-2FL";
const ORIGIN: [f64; 3] = [0.0, 0.0, 20.0];

/// A block of 40 x 40 x 20 with two setups and a tilted Slot in the first.
fn job() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let mut p = seed_params(OpType::Slot.ordinal());
    *p.tilt_slot().expect("Slot takes a tilted plane") = Some(Tilt { a_deg: 0.0, b_deg: 0.0, origin: ORIGIN, basis_version: 1 });
    if let OpParams::Slot { a, b, .. } = &mut p {
        (*a, *b) = (Point2::new(-5.0, 0.0), Point2::new(5.0, 0.0));
    }
    h.execute(&world, CreateOperation::new(&world, "S", TOOL, SrcRef::Stock, p).expect("create"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    (world, h)
}

fn stored(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "S").expect("S")).expect("operation")
}

fn origin(op: &Operation) -> [f64; 3] {
    op.params.tilt().expect("a tilted plane").origin
}

fn shift(x: f64) -> Location {
    Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() }
}

fn align(world: &World, h: &mut History, setup: &str, to: Option<Location>) {
    h.execute(world, AlignPartToSetup::new(world, setup, to).expect("align"));
}

#[test]
fn a_move_to_another_setup_keeps_a_tilted_plane_on_the_part() {
    for shifted in ["Setup1", "Setup2"] {
        let (world, mut h) = job();
        align(&world, &mut h, shifted, Some(shift(30.0)));
        h.execute(&world, SetOperationSetup::new(&world, "S", Some("Setup2")).expect("move"));
        align(&world, &mut h, shifted, None);
        assert_eq!(origin(&stored(&world)), ORIGIN, "{shifted} was shifted");
    }
}

#[test]
fn a_paste_after_a_shift_keeps_a_tilted_plane_on_the_part_and_follows_a_move() {
    let (world, mut h) = job();
    let mut op = stored(&world);
    let copied = Places::copy(&world, &op);
    align(&world, &mut h, "Setup1", Some(shift(30.0)));
    copied.place(&world, "S2", &mut op, &mut Vec::new()).expect("paste");
    assert_eq!(origin(&op), ORIGIN, "the shift is of the setup");
    h.execute(&world, MoveModel::new(&world, "part", shift(5.0)).expect("move"));
    copied.place(&world, "S2", &mut op, &mut Vec::new()).expect("paste");
    assert_eq!(origin(&op), [5.0, 0.0, 20.0], "the part moved");
}

#[test]
fn a_move_of_the_part_in_a_turned_setup_moves_a_tilted_plane_with_it() {
    let (world, mut h) = job();
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    h.execute(&world, MoveModel::new(&world, "part", shift(30.0)).expect("move"));
    align(&world, &mut h, "Setup1", None);
    assert_eq!(origin(&stored(&world)), [30.0, 0.0, 20.0]);
    assert!(GenerateOperation::new(&world, "S").is_ok(), "the plane is on the part again");
}
