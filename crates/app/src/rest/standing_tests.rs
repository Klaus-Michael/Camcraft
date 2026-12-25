//! #8911: a setup probe in a file that was saved before the walk started on the
//! block of a setup with no operation.
//! Provenance: our own blocks, our own numbers.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::{Height, HeightReference, OpParams, OpStatus, SrcRef, status_of};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

fn block(world: &World, h: &mut History, setup: &str, dz: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Default::default()).expect("a block"));
}

fn drill() -> OpParams {
    let above = |dz| Height::of(HeightReference::TopOfStock, dz);
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: above(10.0), retract_z: Some(above(4.0)),
        top_z: above(0.0), bottom_z: None, cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0,
        holes: vec![hole], cross: Vec::new(), picks: Default::default(), deep_peck: None,
    }
}

/// Setup1 (a Drill), Setup2 (turned, no operation), Setup3 (a Drill) and Setup4
/// (the probe). Each has its own block of 20, and the last three are one hold.
fn job() -> (World, History) {
    let (world, mut h) = (crate::world::new_world(), History::default());
    for name in ["PRB-0400", "DR-0400"] {
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    block(&world, &mut h, "Setup1", 20.0);
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0))));
    for (from, name) in [("Setup1", "Setup2"), ("Setup2", "Setup3"), ("Setup3", "Setup4")] {
        h.execute(&world, CreateSetup::new(&world, None, Some(from)).expect("the next setup"));
        if name == "Setup2" {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, 90.0]).expect("turn"));
        }
        if crate::setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("its own stock"));
        }
        block(&world, &mut h, name, 20.0);
    }
    for (setup, name) in [("Setup1", "Drill1"), ("Setup3", "Drill3")] {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        h.execute(&world, CreateOperation::new(&world, name, "DR-0400", SrcRef::Stock, drill()).expect("drill"));
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup4", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("the probe"));
    for name in ["Drill1", "Drill3", "ProbeWCS1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    (world, h)
}

/// The path touches at 20 and 15 is real: the block of Setup2 is lower, and the
/// version before #8911 did not read it. Its file must not post that height.
#[test]
fn a_height_from_before_the_empty_setup_was_read_is_stale_and_does_not_post() {
    let (world, mut h) = job();
    block(&world, &mut h, "Setup2", 15.0);
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let mut op = model::operation_of(&world, &e).expect("op");
    BEFORE_8911.set(true);
    op.stamp = crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref());
    e.entity_view(&world).set(op);
    let before = status_of(&world, &e);
    BEFORE_8911.set(false);
    assert_eq!(before, OpStatus::Ok, "the version before #8911 takes its own height as current");

    let path = std::env::temp_dir().join(format!("camcraft-8911-{}.camproj", std::process::id()));
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    let loaded = crate::project::load(&back, &path);
    let _ = std::fs::remove_file(&path);
    loaded.expect("load");
    let e = model::find_by_name(&back, "ProbeWCS1").expect("the probe loads");
    let old = model::toolpath_of(&back, &e).expect("the old path is in the file");
    let touch = old.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((touch - 20.0).abs() < 1e-6, "the old height: {touch}");
    assert_eq!(status_of(&back, &e), OpStatus::Stale);
    let why = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("the old height is not posted");
    assert!(why.contains("ProbeWCS1: inputs moved since generation"), "{why}");
}
