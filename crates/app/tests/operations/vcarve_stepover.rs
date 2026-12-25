//! #8134: a V-Carve with flat clearing refuses a floor stepover that
//! leaves a rib of the full depth, and nothing posts. A 40 x 30 mm carving
//! 2 mm deep with the 6 mm, 90 degree V-bit: the cone cuts 4 mm wide.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8134): covers app::operation::vcarve_op,
//! motion::machining2d::vcarve_reach, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const VBIT: &str = "CM-0600-90";

fn carve(on: bool, step: f64) -> OpParams {
    let mut p = seed_params(OpType::VCarve.ordinal());
    if let OpParams::VCarve { clearance_z, top_z, bottom_z, flat_clear, flat_stepover, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(10.0), Height::fixed(8.0));
        (*flat_clear, *flat_stepover) = (on, step);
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
    let out = std::env::temp_dir().join(format!("camcraft-8134-{tag}-{}.nc", std::process::id()));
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
fn a_v_carve_floor_stepover_that_leaves_ribs_is_refused_and_does_not_post() {
    for step in [2.0, 5.0, 20.0] {
        let (world, mut h) = job(VBIT, 10.0, SrcRef::Stock, carve(true, step));
        let why = refusal(&world);
        assert!(why.contains(&format!("floor stepover {step:.3} mm leaves bands")) && why.contains("at most 1.990 mm"), "{why}");
        holds_the_post(&world, &format!("{step}"));
        regenerates(&world, &mut h, carve(true, 1.99));
    }
}

#[test]
fn a_v_carve_without_flat_clearing_reads_no_floor_stepover() {
    let (world, _h) = job(VBIT, 10.0, SrcRef::Stock, carve(false, 20.0));
    assert!(GenerateOperation::new(&world, "O").is_ok());
    let (world, _h) = job(VBIT, 10.0, SrcRef::Stock, carve(true, 0.25));
    assert!(GenerateOperation::new(&world, "O").is_ok(), "the default floor stepover");
}
