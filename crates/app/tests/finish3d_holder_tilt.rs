//! #5623 / #5634 review: the 3D Finish holder tilt's widest lean is
//! refused when the command is made, by the generator's own range rule:
//! absent, or finite, more than 0 and at most 85 degrees. Create and
//! edit both refuse every value outside it, and take the edges inside.
//!
//! Gate map: covers app::operation (types::sane), app::commands (operation create, edit).
//! Provenance: our own regression of a review finding; a made-up 20 x 20 x 10 mm block.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{tools, world};
use flecs_ecs::prelude::World;

const TOOL: &str = "BN-0600";

fn document() -> (World, History) {
    let world = world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let loc = Location { pos: Point3::new(10.0, 10.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 28.0, dy: 28.0, dz: 12.0 }, loc).unwrap());
    let tool = tools::catalog().into_iter().find(|(name, _)| *name == TOOL).unwrap().1;
    h.execute(&world, AddTool::new(&world, TOOL, tool).unwrap());
    (world, h)
}

fn finish(tilt: Option<f64>) -> OpParams {
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { holder_tilt, clearance_z, top_z, bottom_z, .. } = &mut p else {
        panic!("expected the 3D Finish seed");
    };
    (*holder_tilt, *clearance_z, *top_z, *bottom_z) = (tilt, Height::fixed(18.0), Height::fixed(10.0), Height::fixed(0.0));
    p
}

fn create(world: &World, name: &str, tilt: Option<f64>) -> Result<CreateOperation, String> {
    CreateOperation::new(world, name, TOOL, SrcRef::Entity("part".into()), finish(tilt)).map_err(|e| e.to_string())
}

#[test]
fn a_holder_tilt_outside_its_range_is_refused_when_the_command_is_made() {
    let (world, mut h) = document();
    for good in [None, Some(30.0), Some(85.0), Some(0.25)] {
        assert!(create(&world, "probe", good).is_ok(), "{good:?} is a holder tilt");
    }
    h.execute(&world, create(&world, "Finish", None).unwrap());
    for bad in [0.0, -1.0, 85.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let why = create(&world, "probe", Some(bad)).map(|_| ()).expect_err("create refuses");
        assert!(why.contains("holder tilt"), "{bad}: the refusal names the holder tilt: {why}");
        let edit = EditOperationParams::new(&world, "Finish", finish(Some(bad))).map(|_| ());
        assert!(edit.is_err(), "{bad}: edit refuses");
        assert!(!finish(Some(bad)).is_sane(), "{bad}: not sane");
    }
    assert!(EditOperationParams::new(&world, "Finish", finish(Some(30.0))).is_ok(), "edit takes a lean in range");
}
