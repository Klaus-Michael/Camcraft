//! #8137: a Trochoidal Slot refuses a forward step whose loops leave more
//! than a finishing cusp on the walls, and nothing posts. The slot is the
//! issue's: 16 mm wide, 4 mm deep, with a 10 mm end mill.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8137): covers app::operation::trochoid_op,
//! motion::machining2d::trochoid_reach, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const MILL: &str = "EM-1000-4FL";

fn slot(forward: f64, limit: f64) -> OpParams {
    let mut p = seed_params(OpType::TrochoidalSlot.ordinal());
    if let OpParams::TrochoidalSlot { clearance_z, top_z, bottom_z, step, max_engagement, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(10.0), Height::fixed(6.0));
        (*step, *max_engagement) = (forward, limit);
    }
    p
}

fn job(tool: &str, stock_dz: f64, source: SrcRef, params: OpParams) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-20.0, -15.0, 0.0), Point3::new(20.0, 15.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = StockShape::Box { dx: 40.0, dy: 30.0, dz: stock_dz };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "O", tool, source, params).expect("created; generate judges it"));
    (world, h)
}

fn refusal(world: &World) -> String {
    GenerateOperation::new(world, "O").err().map(|e| e.to_string()).expect("the operation is refused")
}

/// Nothing posts and no file is written.
fn holds_the_post(world: &World, tag: &str) {
    let out = std::env::temp_dir().join(format!("camcraft-8137-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(world, &out).is_err(), "{tag}: nothing posts");
    assert!(!out.exists(), "{tag}: no file is written");
}

fn regenerates(world: &World, h: &mut History, params: OpParams) {
    h.execute(world, EditOperationParams::new(world, "O", params).expect("edit"));
    h.execute(world, GenerateOperation::new(world, "O").expect("the named limit generates"));
    let e = model::find_by_name(world, "O").expect("op");
    assert!(model::toolpath_of(world, &e).is_some(), "a path is cached");
}

#[test]
fn a_trochoidal_step_that_leaves_cusps_is_refused_and_does_not_post() {
    for step in [10.0, 16.0] {
        let (world, mut h) = job(MILL, 10.0, SrcRef::Stock, slot(step, 180.0));
        let why = refusal(&world);
        // The refusal names the cusp law; the magnitude of the named step
        // is pinned by the motion reach tests on their own spans.
        assert!(why.contains(&format!("forward step {step:.3} mm leaves bands the tool cannot reach (the cusp law holds at steps of at most")), "{why}");
        holds_the_post(&world, &format!("{step}"));
        regenerates(&world, &mut h, slot(5.0, 180.0));
    }
}

#[test]
fn the_default_engagement_limit_still_cuts_a_long_step_short() {
    let (world, _h) = job(MILL, 10.0, SrcRef::Stock, slot(12.0, 90.0));
    assert!(GenerateOperation::new(&world, "O").is_ok());
}
