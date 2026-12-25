//! A drilled block: a program with no op for the play layer (#6927).
//! Provenance: our own fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, IDENTITY_Q};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// One drill cycle into a `side` x `side` block: no op for the layer.
pub fn drilled_doc(side: f64) -> World {
    let world = new_world();
    let mut history = History::default();
    let loc = Location { pos: Point3::ZERO, rot: IDENTITY_Q };
    let cmd = SetStock::new(&world, StockShape::Box { dx: side, dy: side, dz: 20.0 }, loc);
    history.execute(&world, cmd.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0500").map(|(_, t)| t).expect("catalog entry");
    history.execute(&world, AddTool::new(&world, "DR-0500", tool).expect("catalog tool"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(24.0)),
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Peck,
        peck: 3.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 180.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 2.5, entry_z: 20.0, floor_z: 14.0, through: false, stepped: false }],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    let cmd = CreateOperation::new(&world, "Drill1", "DR-0500", SrcRef::Stock, params);
    history.execute(&world, cmd.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    world
}
