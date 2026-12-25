//! #7776: the V2 2D Contour on a roughed square pocket: straight walls and
//! sharp inside corners. The fit takes each straight wall as one line part,
//! and the corner places of the clearing let the lap reach every corner.
//! #8184: with turning-point blends, both planners plan the pocket, and the
//! V2 lap rides one arc at each turn without a gouge.
//! Provenance: our own tests over the plane geometry of a square pocket.

use super::{FLOOR, OP, TOOL, cached, floor_cuts, pocket_job, to_segment};
use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, GenerateOperation};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::posting::{op_streams, verification_gate};
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::operation::OpParams;
use camcraft_app::{model, operation};

/// The half-width of the square pocket.
const SQ_HALF: f64 = 12.0;

/// The corners of the square pocket, counter-clockwise from (-12, -12).
fn corner(i: usize, z: f64) -> Point3 {
    let s = SQ_HALF;
    let (x, y) = match i % 4 {
        0 => (-s, -s),
        1 => (s, -s),
        2 => (s, s),
        _ => (-s, s),
    };
    Point3::new(x, y, z)
}

/// A 40x40x8 block with one blind square pocket of half-width [`SQ_HALF`]
/// down to [`FLOOR`]. Both loops run counter-clockwise, and each face takes
/// the winding of the round block in `super`.
fn square_block() -> Mesh {
    let outer = |i: usize, z: f64| {
        let s = 20.0;
        let (x, y) = match i % 4 {
            0 => (-s, -s),
            1 => (s, -s),
            2 => (s, s),
            _ => (-s, s),
        };
        Point3::new(x, y, z)
    };
    let mut f = Vec::new();
    for k in 0..4usize {
        let j = k + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(corner(j, 8.0), corner(k, 8.0), outer(k, 8.0), outer(j, 8.0));
        quad(corner(k, 8.0), corner(j, 8.0), corner(j, FLOOR), corner(k, FLOOR));
        quad(outer(j, 8.0), outer(k, 8.0), outer(k, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), corner(k, FLOOR), corner(j, FLOOR)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(k, 0.0)));
    }
    Mesh::from_facets(f)
}

/// The cut points on the floor level, with every line move sampled along
/// its chord: the square lap is lines, and its endpoints alone would hide a
/// rest along a wall.
fn dense_cuts(path: &Toolpath) -> Vec<(f64, f64)> {
    let mut cuts = floor_cuts(path);
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - FLOOR).abs() < 1e-9 && m.arc.is_none()) {
        let n = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) / 0.5).ceil() as usize;
        for k in 1..=n {
            let t = k as f64 / n as f64;
            cuts.push((m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y)));
        }
    }
    cuts
}

/// #7776: a roughed square pocket plans, and its finish reaches the walls.
/// The stock simulation judges the path: no gouge cell. The post holds it
/// with the one exact line, as every V2 path is held.
#[test]
fn v2_contour_of_a_roughed_square_pocket_neither_gouges_nor_leaves_rest() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), square_block());
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 generates"));
    let path = cached(&world).expect("path");
    // #7776: the straight wall is planned as line moves.
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - FLOOR).abs() < 1e-9),
        "the square wall is planned as line moves"
    );
    let cuts = dense_cuts(&path);
    let wall = |k: usize| (corner(k, FLOOR), corner(k + 1, FLOOR));
    let r_tool = 3.0;
    // No gouge: the tool never comes nearer to a wall than its radius.
    let nearest = cuts
        .iter()
        .map(|&p| (0..4).map(|k| to_segment(p, wall(k).0, wall(k).1)).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest >= r_tool - 0.005, "gouge: {nearest}");
    // No rest at the middle of each wall: the lap comes to the wall all
    // round. The sharp corners keep the physical rest of a round tool; this
    // pin does not ask for it (docs/decisions/7776-straight-walls.md).
    for k in 0..4 {
        let (a, b) = wall(k);
        let m = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let near = cuts.iter().map(|p| (p.0 - m.0).hypot(p.1 - m.1)).fold(f64::INFINITY, f64::min);
        assert!(near <= r_tool + 0.01, "rest at {m:?}: {near}");
    }
    let sim = simulate_document(&world).expect("the simulation judges the V2 path");
    assert_eq!(sim.dev.gouge_cells, 0, "the simulation finds a gouge of the V2 path");
    // The post gate holds it with the one exact line, and no other check
    // refuses it: the sim judged it, so no "did not judge" line.
    let hold = format!(
        "{OP}: the path is experimental (DEBUGGING V2 PATHS) and cannot be posted - turn DEBUGGING V2 PATHS off and generate again"
    );
    let held = verification_gate(&world);
    assert!(held.contains(&hold), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| **p != hold).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");
    // The operation row shows the hold as one review finding.
    let row = model::find_by_name(&world, OP).expect("op");
    assert_eq!(operation::post_hold(&world, &row).review, 1, "the row shows the V2 hold");
    // The records of the post are never written.
    let streams = op_streams(&world);
    assert_eq!(streams.err(), Some(hold), "the post writes no record of a V2 path");

    // The old planner and its output do not change.
    set_planner_choice(&world, false);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 generates");
    assert!(old.notes.iter().all(|n| !n.contains("experimental")), "{:?}", old.notes);
    assert_ne!(old, path);
}
/// #8184: a contour with turning-point blends plans on v1 and on v2. The V2
/// lap rides one arc of the tool radius at each turn; it passes the gouge
/// check (no tool centre nearer to a wall than the radius, and the stock
/// simulation finds no gouge cell), and the post holds it. The old planner
/// gives the path of a plain generate.
#[test]
fn a_contour_with_blends_plans_on_v1_and_on_v2_and_v2_passes_the_gouge_check() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), square_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let mut params = model::operation_of(&world, &e).expect("operation").params;
    if let OpParams::Contour { blend_turns, .. } = &mut params {
        *blend_turns = true;
    }
    h.execute(&world, EditOperationParams::new(&world, OP, params).expect("blends on"));
    let op = model::operation_of(&world, &e).expect("operation");
    set_planner_choice(&world, false);
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 plans the blends");
    assert!(old.notes.iter().all(|n| !n.contains("experimental")), "{:?}", old.notes);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).unwrap_or_else(|e| panic!("v2 plans the blends: {e}")));
    let path = cached(&world).expect("the V2 path");
    assert!(path.notes.iter().any(|n| n.contains("DEBUGGING V2 PATHS")), "a V2 path: {:?}", path.notes);
    let (r_tool, lap) = (3.0, SQ_HALF - 3.0);
    // One arc of the tool radius about each corner centre.
    let c = lap - r_tool;
    let turns = path
        .moves
        .iter()
        .filter(|m| (m.to.z - FLOOR).abs() < 1e-9)
        .filter_map(|m| m.arc.as_ref().map(|a| (m, a)))
        .filter(|(m, a)| {
            let r = (m.from.x - a.center.x).hypot(m.from.y - a.center.y);
            (r - r_tool).abs() < 1e-3 && (a.center.x.abs() - c).abs() < 1e-3 && (a.center.y.abs() - c).abs() < 1e-3
        })
        .count();
    assert_eq!(turns, 4, "one blend at each turn");
    // No gouge: the tool never comes nearer to a wall than its radius.
    let cuts = dense_cuts(&path);
    let wall = |k: usize| (corner(k, FLOOR), corner(k + 1, FLOOR));
    let nearest = cuts
        .iter()
        .map(|&p| (0..4).map(|k| to_segment(p, wall(k).0, wall(k).1)).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest >= r_tool - 0.005, "gouge: {nearest}");
    // Each corner keeps the rest of its blend: no cut nearer the lap corner than r (sqrt 2 - 1).
    let rest = r_tool * (std::f64::consts::SQRT_2 - 1.0);
    let near = cuts.iter().map(|p| (p.0 - lap).hypot(p.1 - lap)).fold(f64::INFINITY, f64::min);
    assert!((near - rest).abs() < 0.01, "the corner rest {near}, want {rest}");
    // The stock simulation judges the V2 path: no gouge cell. The post holds it.
    let sim = simulate_document(&world).expect("the simulation judges the V2 path");
    assert_eq!(sim.dev.gouge_cells, 0, "the simulation finds a gouge of the V2 path");
    let hold = format!(
        "{OP}: the path is experimental (DEBUGGING V2 PATHS) and cannot be posted - turn DEBUGGING V2 PATHS off and generate again"
    );
    assert!(verification_gate(&world).contains(&hold), "the post holds the V2 path");
    assert_eq!(op_streams(&world).err(), Some(hold), "the post writes no record of a V2 path");
    // The old planner gives the path of a plain generate, and not the V2 path.
    set_planner_choice(&world, false);
    let (again, _) = operation::generate(&world, &op, OP).expect("v1 plans again");
    assert_eq!(again, old, "the old planner is pure in its inputs");
    assert_ne!(old, path);
}
