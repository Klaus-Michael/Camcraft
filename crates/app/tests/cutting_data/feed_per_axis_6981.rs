//! #6981: the feed that the cutting data suggests on the shipped "Grbl
//! 3-axis" machine (X and Y 4000, Z 1500 mm/min) posts through that
//! machine's own check when a helix entry drives Z well under 1500, and a
//! move that drives Z past 1500 is still refused. The suggestion (the X/Y
//! ceiling) and the post check (each axis's share) agree. A 3D Finish
//! climbs steep walls at its cutting feed, so its suggestion is held to Z.
//! Provenance: our own tests.

use super::*;
use camcraft_app::commands::ImportModel;
use camcraft_app::cutting_limits::follows_slopes;
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpType, seed_params};

const BIT: &str = "Router up-cut 1/4 in";

/// A 12 mm slot 6 mm deep in hardwood, cut with a 1/4 in router bit
/// that enters on a helix, on the shipped Grbl machine.
fn grbl_helix_slot() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Grbl 3-axis").expect("the shipped machine mounts"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Hardwood)).expect("material"));
    h.execute(&world, AddTool::new(&world, BIT, catalog_tool(BIT)).expect("tool"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let mut params = slot_params();
    if let OpParams::Slot { entry, helix_radius, .. } = &mut params {
        *entry = Entry3D::Helix;
        *helix_radius = 2.0;
    }
    h.execute(&world, CreateOperation::new(&world, "Slot1", BIT, SrcRef::Stock, params).expect("create"));
    (world, h)
}

fn shipped_grbl(world: &World) -> Machine {
    camcraft_app::machine::of_setup(world, None).1.expect("the Grbl machine is mounted")
}

/// The suggestion is held to the X/Y ceiling, and the helix entry at that
/// feed posts: each half turn drives Z at about 0.30 of the feed (one turn
/// per two radii of drop), about 1210 mm/min under Z's 1500. Before #6981
/// the check charged every such move Z's 1500 and refused the post.
#[test]
fn the_suggested_feed_posts_a_helix_entry_on_the_grbl_machine() {
    let (world, mut h) = grbl_helix_slot();
    let apply = ApplyCuttingData::new(&world, "Slot1").expect("a suggestion");
    let s = apply.suggestion();
    assert_eq!(s.feed, 4000.0, "held to the machine's X/Y ceiling: {s:?}");
    assert!(s.notes.iter().any(|n| n.contains("held to the machine's 4000")), "{:?}", s.notes);
    h.execute(&world, apply);
    h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate"));
    let path = model::find_by_name(&world, "Slot1")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("a generated path")
        .path;
    // The case under test is in the path: helix arcs at 4000 that move Z.
    let helix: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.arc.is_some() && m.feed == Some(4000.0) && (m.to.z - m.from.z).abs() > 1e-6)
        .collect();
    assert!(!helix.is_empty(), "the slot enters on a helix at the suggested feed");
    let m = shipped_grbl(&world);
    for mv in &helix {
        let z = 4000.0 * camcraft_app::machine::axis_shares(mv)[2];
        assert!(z > 0.0 && z < 1500.0, "Z runs inside its own limit: {z}");
    }
    let c = check_document(&world, &m).expect("checks");
    assert!(c.is_ok(), "the suggested feed passes the machine check: {:?}", c.problems);
    posting::post_setup_unwritten(&world).expect("the suggested feed posts on the Grbl machine");
}

/// The check still refuses what Z cannot do on the same machine: a
/// 45-degree feed move at the suggested 4000 drives Z at 2828.
#[test]
fn a_move_that_drives_z_past_its_limit_is_still_refused_on_the_grbl_machine() {
    let (world, _h) = grbl_helix_slot();
    let m = shipped_grbl(&world);
    let steep = camcraft_app::cl::Move::new(
        camcraft_app::cl::MoveKind::Feed,
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(5.0, 0.0, -5.0),
        Some(4000.0),
    );
    let why = camcraft_app::machine::feed_problem(&m, 3, &steep).expect("refused");
    assert_eq!(
        why,
        "move 3 feeds 4000 mm/min, which drives Z at 2828; Z tops out at 1500, so this move may feed at most 2121"
    );
    // The suggested feed on a move in the X/Y plane is always inside.
    let flat = camcraft_app::cl::Move::new(
        camcraft_app::cl::MoveKind::Feed,
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(3.0, 4.0, 0.0),
        Some(4000.0),
    );
    assert_eq!(camcraft_app::machine::feed_problem(&m, 0, &flat), None);
}

/// A 40 x 20 mm self-made block whose roof climbs along X from Z 2 to Z 32:
/// 37 degrees, so a move up it at 4000 mm/min drives Z at 2400.
fn steep_roof() -> Mesh {
    let ring = |top: bool| {
        [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)]
            .map(|(x, y): (f64, f64)| Point3::new(x, y, if top { 2.0 + 0.75 * (x + 20.0) } else { 0.0 }))
    };
    let ([a, b, c, d], [e, f, g, h]) = (ring(false), ring(true));
    let quads = [[a, d, c, b], [e, f, g, h], [a, b, f, e], [b, c, g, f], [c, d, h, g], [d, a, e, h]];
    Mesh::from_facets(
        quads.into_iter().flat_map(|[p, q, r, s]| [Triangle::new(p, q, r), Triangle::new(p, r, s)]).collect(),
    )
}

/// The issue's job in small: a parallel 3D Finish up a steep roof in
/// hardwood on the shipped Grbl machine.
fn grbl_steep_finish() -> (World, History) {
    const BALL: &str = "Router ball nose 6 mm";
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Grbl 3-axis").expect("the shipped machine mounts"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Hardwood)).expect("material"));
    h.execute(&world, ImportModel::from_mesh("roof", steep_roof()));
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 32.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let mut ball = catalog_tool(BALL);
    ball.shank_len = 60.0 - ball.flute_len;
    h.execute(&world, AddTool::new(&world, BALL, ball).expect("tool"));
    let mut params = seed_params(OpType::Finish3D.ordinal());
    if let OpParams::Finish3D { pattern, stepover, clearance_z, top_z, bottom_z, .. } = &mut params {
        *pattern = FinishPattern::Parallel;
        *stepover = Some(2.0);
        *clearance_z = Height::fixed(42.0);
        *top_z = Height::fixed(32.0);
        *bottom_z = Height::fixed(0.0);
    }
    let op = CreateOperation::new(&world, "Finish", BALL, SrcRef::Entity("roof".into()), params);
    h.execute(&world, op.expect("create"));
    (world, h)
}

/// The suggested feed of a 3D Finish passes the machine's own check on a
/// steep surface. With the X/Y ceiling alone it was 4000, and each move up
/// the roof was refused ("which drives Z at ...; Z tops out at 1500").
#[test]
fn the_suggested_feed_of_a_steep_3d_finish_passes_the_grbl_machine() {
    let (world, mut h) = grbl_steep_finish();
    let apply = ApplyCuttingData::new(&world, "Finish").expect("a suggestion");
    let s = apply.suggestion().clone();
    h.execute(&world, apply);
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
    let path = model::find_by_name(&world, "Finish")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("a generated path")
        .path;
    // The case under test is in the path: cuts at the suggested feed whose
    // Z share would pass 1500 at the X/Y ceiling.
    let steep = path
        .moves
        .iter()
        .filter(|m| m.feed == Some(s.feed) && 4000.0 * camcraft_app::machine::axis_shares(m)[2] > 1500.0)
        .count();
    assert!(steep > 5, "the raster climbs the roof at the suggested feed: {steep} moves");
    let c = check_document(&world, &shipped_grbl(&world)).expect("checks");
    assert!(c.is_ok(), "the suggested feed passes the machine check: {:?}", c.problems);
    assert_eq!(s.feed, 1500.0, "held to Z: {s:?}");
    assert!(s.notes.iter().any(|n| n == "4000 mm/min held to the machine's 1500"), "{:?}", s.notes);
    assert!(s.notes.iter().any(|n| n.contains("can drive Z at the whole feed")), "{:?}", s.notes);
}

/// The kinds whose cuts lie in level planes keep the X/Y ceiling; the kinds
/// that follow a surface or a 3D edge do not.
#[test]
fn only_the_kinds_that_follow_slopes_are_held_to_z() {
    let sloped = |k: OpType| follows_slopes(&seed_params(k.ordinal()));
    for k in [
        OpType::VCarve,
        OpType::Finish3D,
        OpType::Deburr,
        OpType::MultiAxisDeburr,
        OpType::Contour5D,
        OpType::Parallel5D,
        OpType::Swarf,
        OpType::AdvancedSwarf,
        OpType::RotaryContour,
        OpType::RotaryParallel,
        OpType::RotaryOffset,
        OpType::RotaryFlow,
        OpType::RotaryGuided,
        OpType::MultiAxisRough,
        OpType::MultiAxisContour,
        OpType::Flow5D,
    ] {
        assert!(sloped(k), "{k:?} can climb at its cutting feed");
    }
    for k in [
        OpType::Face,
        OpType::Contour,
        OpType::Pocket,
        OpType::Adaptive2D,
        OpType::Offset2D,
        OpType::Slot,
        OpType::TrochoidalSlot,
        OpType::Chamfer2D,
        OpType::Engrave,
        OpType::Circular,
        OpType::Pocket3D,
        OpType::Trace,
    ] {
        assert!(!sloped(k), "{k:?} cuts in level planes");
    }
    let mut edge_follow = seed_params(OpType::Trace.ordinal());
    if let OpParams::Trace { edge, .. } = &mut edge_follow {
        *edge = Some(Default::default());
    }
    assert!(follows_slopes(&edge_follow), "a Trace that follows a 3D edge climbs with it");
}
