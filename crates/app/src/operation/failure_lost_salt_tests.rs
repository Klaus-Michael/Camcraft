//! #7072: the lost-coverage salt moves the stamp of a 3D Finish and of a
//! multi-axis kind only, so a cache saved before the `lost` list reads
//! Stale, not complete. A Face keeps its stamp. Provenance: our own
//! staleness design (see `stamp`), the #6168 pattern.

use super::super::*;
use super::SKIP_LOST_SALT;

use crate::commands::{AddTool, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::operation::Height;
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "BN-0600";

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
    let stock = StockShape::Box { dx: 32.0, dy: 32.0, dz: 22.0 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn face() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        floor_stock: 0.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(21.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The seeded parameters of `ty`, as a new operation of that kind gets them.
fn seeded(ty: OpType) -> OpParams {
    (ty.info().seed)(&Carried::of(&face()))
}

fn now_and_before(world: &World, params: &OpParams) -> (GenStamp, GenStamp) {
    let part = SrcRef::Entity("part".into());
    let now = current_stamp(world, TOOL, &part, params, "Op", None).expect("digest");
    SKIP_LOST_SALT.with(|c| c.set(true));
    let old = current_stamp(world, TOOL, &part, params, "Op", None);
    SKIP_LOST_SALT.with(|c| c.set(false));
    (now, old.expect("digest"))
}

#[test]
fn the_7072_salt_moves_the_3d_finish_and_multi_axis_stamps_only() {
    let world = world();
    for ty in [OpType::Finish3D, OpType::Flow5D, OpType::Contour5D, OpType::RotaryParallel] {
        let (now, old) = now_and_before(&world, &seeded(ty));
        assert_ne!(now, old, "{ty:?}: a cache saved before the lost list reads Stale");
    }
    let (now, old) = now_and_before(&world, &face());
    assert_eq!(now, old, "a Face keeps its stamp");
}
