//! The read of the columns: in 64 blocks at most, with the result of one column after
//! the other.
//! Provenance: our own fixtures.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use crate::geometry::cube;
use crate::held_stock::{Held, rough};
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::Location;
use crate::setup_align::AlignPreset;
use crate::stock::StockShape;
use crate::world::new_world;

/// A plate 120 x 90 x 20 with a Face in Setup1, turned over in Setup2.
fn faced() -> (World, Held) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -40.0, 0.0), Point3::new(50.0, 40.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 90.0, dz: 20.0 }, at).expect("stock"));
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("tool");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(17.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", name, SrcRef::Stock, face).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("path"));
    let held = rough(&world, Some("Setup2")).expect("known").expect("taken over");
    (world, held)
}

fn bits(columns: &[Spans]) -> Vec<Vec<[u64; 2]>> {
    columns.iter().map(|c| c.iter().map(|s| [s.0.to_bits(), s.1.to_bits()]).collect()).collect()
}

#[test]
fn the_blocks_give_the_columns_of_one_after_the_other() {
    let (_world, held) = faced();
    let body = held.body();
    let n = body.dex.nx * body.dex.ny;
    assert!(n > 100 * BLOCKS, "{n} columns");
    let one_by_one: Vec<Spans> = (0..n).map(|k| material(body, k)).collect();
    assert_eq!(bits(&read_columns(body)), bits(&one_by_one));
}

/// The bound on the stack of a worker. Without it a pool of 80 makes 128 blocks or more
/// from a large grid. An overflow itself is no test: it does not come in each run.
#[test]
fn a_grid_of_each_size_goes_into_64_blocks_at_most() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let pool = rayon::ThreadPoolBuilder::new().num_threads(80).build().expect("pool");
    for n in [0, 1, 63, 64, 65, 1000, 172_800, 3_000_000] {
        let blocks = AtomicUsize::new(0);
        // The first closure runs one time for each block.
        let start = || blocks.fetch_add(1, Ordering::Relaxed);
        let sum: usize = pool.install(|| in_blocks(n).map_init(start, |_, k| k).sum());
        assert_eq!(sum, n * n.saturating_sub(1) / 2, "{n}: each number one time");
        let blocks = blocks.into_inner();
        assert!(blocks <= 64, "{n} columns in {blocks} blocks");
    }
}
