//! #6549: the Face salt moves a Face stamp and no other kind's. Provenance:
//! our own staleness design (see `stamp`), the #6124 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::stock::StockShape;
use crate::links::Links;
use crate::machining2d::{AdaptiveMethod, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::operation::Height;
use crate::tools::catalog;

const TOOL: &str = "EM-1000-4FL";

thread_local! {
    static SKIP_FACE_FEED_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn skip_salt() -> bool {
    SKIP_FACE_FEED_SALT.with(std::cell::Cell::get)
}

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 32.0, dy: 32.0, dz: 22.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn face(stepdown: Option<f64>) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(21.0),
        top_z: None,
        stepdown,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn pocket3d() -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: Height::fixed(2.0),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn now_and_before(world: &World, params: &OpParams) -> (GenStamp, GenStamp) {
    let now = current_stamp(world, TOOL, &SrcRef::Stock, params, "Op", None).expect("digest");
    SKIP_FACE_FEED_SALT.with(|c| c.set(true));
    let old = current_stamp(world, TOOL, &SrcRef::Stock, params, "Op", None);
    SKIP_FACE_FEED_SALT.with(|c| c.set(false));
    (now, old.expect("digest"))
}

#[test]
fn the_6549_salt_moves_a_face_stamp_and_no_other_kind() {
    let world = world();
    for params in [face(None), face(Some(0.5))] {
        let (now, old) = now_and_before(&world, &params);
        assert_ne!(now, old, "a Face cache saved before the salt reads Stale");
    }
    let (now, old) = now_and_before(&world, &pocket3d());
    assert_eq!(now, old, "a 3D Pocket keeps its stamp");
}
