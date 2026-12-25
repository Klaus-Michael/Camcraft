//! #7754: one job on both planners. [`both`] generates the same operation on
//! the same world setup under v1 and v2 and gives, for each, the toolpath
//! or the refusal text. A kind with no v2 path is refused by name and gives
//! no path - never the v1 path in its place. #7774: 2D Contour has one, read
//! here on a roughed round pocket against its wall. #7786: 2D Pocket has one,
//! read in `planner_compare::pocket`. #7798: so has 2D Adaptive, read in
//! `planner_compare::adaptive`.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7754, #7774, #7785, #7777, #7779, #7781, #7775, #7776, #8193, #8182, #8184): covers app::operation (generate/v2,
//! run_job, generate/v2/contour, planner_choice, post_hold, kept_rejudge),
//! app::posting (posting_review), app::rest (ahead), app::stock_sim,
//! app::stock_play.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cylinder};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, planner_env_override, set_planner_choice};
use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::path_picks::PathPick;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting::{op_streams, verification_gate};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_play::PlaySeed;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub(super) const OP: &str = "Op1";
pub(super) const TOOL: &str = "EM-0600-4FL";

/// What one planner gave for one job.
#[derive(Debug)]
pub(super) enum Planned {
    Path(Box<Toolpath>),
    Refused(String),
}

/// A 4 mm disc in an 18 mm box stock, one end mill and one operation.
fn job(kind: OpType) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part: Mesh = cylinder(4.0, 10.0, 16);
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 18.0, dy: 18.0, dz: 10.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut params = operation::seed_params(kind.ordinal());
    if let OpParams::Contour { top_z, bottom_z, .. }
    | OpParams::Pocket { top_z, bottom_z, .. }
    | OpParams::Pocket3D { top_z, bottom_z, .. } = &mut params
    {
        *top_z = Height::fixed(10.0);
        // One shallow level keeps the debug run short.
        *bottom_z = Height::fixed(9.0);
    }
    let create = CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), params).expect("create");
    h.execute(&world, create);
    (world, h)
}

pub(super) fn cached(world: &World) -> Option<Toolpath> {
    let e = model::find_by_name(world, OP).expect("op");
    model::toolpath_of(world, &e).map(|c| c.path.clone())
}

/// Generate `kind`'s job under one Settings choice.
fn under(kind: OpType, v2: bool) -> Planned {
    let (world, mut h) = job(kind);
    set_planner_choice(&world, v2);
    match GenerateOperation::new(&world, OP) {
        Ok(cmd) => {
            h.execute(&world, cmd);
            Planned::Path(Box::new(cached(&world).expect("a generated op has its path")))
        }
        Err(e) => {
            assert!(cached(&world).is_none(), "{kind}: a refusal leaves no toolpath");
            Planned::Refused(e.to_string())
        }
    }
}

/// The harness: the same job on v1 and on v2.
fn both(kind: OpType) -> (Planned, Planned) {
    (under(kind, false), under(kind, true))
}

#[test]
fn one_job_on_both_planners_gives_the_v1_path_and_the_v2_refusal() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let kind = OpType::Pocket3D;
    let (old, new) = both(kind);
    let Planned::Path(old) = old else { panic!("{kind}: v1 generates: {old:?}") };
    assert!(!old.moves.is_empty(), "{kind}: v1 cuts");
    let Planned::Refused(text) = new else { panic!("{kind}: v2 has no path yet - no v1 fallback") };
    assert!(text.contains(&format!("the new path planner does not plan {kind} yet")), "{text}");
    assert!(text.contains(&format!("turn {DEBUG_V2_PATHS} off")), "{text}");
    // No drift: the harness's v1 is a plain generate on an untouched world.
    let (world, _h) = job(kind);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (plain, _) = operation::generate(&world, &op, OP).expect("plain generate");
    assert_eq!(*old, plain, "{kind}: the v1 path is the plain one");
}

#[path = "planner_compare_frames.rs"] mod frames;

#[path = "planner_compare_square.rs"] mod square;
#[path = "planner_compare_post_hold.rs"] mod post_hold;
#[path = "planner_compare_stamp.rs"] mod stamp;
#[path = "planner_compare_parity.rs"] mod parity;
#[path = "planner_compare_outside.rs"] mod outside; // #7775: an outside contour under both planners
#[path = "planner_compare_leads.rs"] mod leads;
#[path = "planner_compare_entry.rs"] mod entry;

/// The radius of the round pocket (#7774), the facets of its wall, its floor.
pub(super) const POCKET_R: f64 = 15.0;
pub(super) const FACETS: usize = 128;
pub(super) const FLOOR: f64 = 3.0;

pub(super) fn wall_point(r: f64, i: usize, z: f64) -> Point3 {
    let a = std::f64::consts::TAU * (i % FACETS) as f64 / FACETS as f64;
    Point3::new(r * a.cos(), r * a.sin(), z)
}

/// A 40x40x8 block with one blind round pocket down to [`FLOOR`].
fn pocket_block() -> Mesh {
    let outer = |i: usize, z: f64| {
        let p = wall_point(1.0, i, z);
        let s = p.x.abs().max(p.y.abs());
        Point3::new(p.x * 20.0 / s, p.y * 20.0 / s, z)
    };
    let inner = |i: usize, z: f64| wall_point(POCKET_R, i, z);
    let mut f = Vec::new();
    for i in 0..FACETS {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(inner(j, 8.0), inner(i, 8.0), outer(i, 8.0), outer(j, 8.0));
        quad(inner(i, 8.0), inner(j, 8.0), inner(j, FLOOR), inner(i, FLOOR));
        quad(outer(j, 8.0), outer(i, 8.0), outer(i, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), inner(i, FLOOR), inner(j, FLOOR)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
    }
    Mesh::from_facets(f)
}

pub(super) fn floor_pick(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - FLOOR).abs() < 1e-6)
        .map(|fa| fa.id)
        .expect("the floor face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

/// The picked pocket of `block`, and with `rough` a 2D Pocket of that tool
/// that leaves 0.2 on its wall.
fn pocket_job(rough: Option<&str>, block: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", block));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let src = floor_pick(&world);
    if let Some(rough) = rough {
        if rough != TOOL {
            let t = catalog().into_iter().find(|(n, _)| *n == rough).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, rough, t).expect("rough tool"));
        }
        let mut p = operation::seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, climb, .. } = &mut p {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
            *retract_z = Some(Height::fixed(10.0));
            // Conventional: V2 refuses it (#7795), so its v1 path stays current beside a V2 Contour.
            (*stepdown, *stock_to_leave, *stepover, *climb) = (5.0, 0.2, 2.0, false);
        }
        h.execute(&world, CreateOperation::new(&world, "Op0", rough, src.clone(), p).expect("rough"));
        h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate the roughing"));
    }
    let mut p = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, src, p).expect("contour"));
    (world, h)
}

/// The distance in XY from `p` to the segment `a`-`b`.
pub(super) fn to_segment(p: (f64, f64), a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((p.0 - a.x) * dx + (p.1 - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.x - t * dx).hypot(p.1 - a.y - t * dy)
}

/// The points of the feeds on the floor level, each arc sampled.
pub(super) fn floor_cuts(path: &Toolpath) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - FLOOR).abs() < 1e-9) {
        let Some(arc) = &m.arc else {
            out.push((m.to.x, m.to.y));
            continue;
        };
        let c = arc.center;
        let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
        let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
        let tau = std::f64::consts::TAU;
        let sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
        let r = (m.from.x - c.x).hypot(m.from.y - c.y);
        for k in 0..=200 {
            let a = a0 + sweep * f64::from(k) / 200.0;
            out.push((c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    out
}

#[test]
fn v2_contour_of_a_roughed_round_pocket_neither_gouges_nor_leaves_rest() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(TOOL), pocket_block());
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 generates"));
    let path = cached(&world).expect("path");
    let cuts = floor_cuts(&path);
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    let r_tool = 3.0;
    // No gouge: the tool never comes nearer to the wall than its radius.
    let nearest = cuts
        .iter()
        .map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest >= r_tool - 0.005, "gouge: {nearest}");
    // No rest: each point of the wall is within the tolerance of the tool.
    for i in 0..FACETS * 2 {
        let (a, b) = wall(i / 2);
        let t = (i % 2) as f64 * 0.5;
        let w = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
        let near = cuts.iter().map(|p| (p.0 - w.0).hypot(p.1 - w.1)).fold(f64::INFINITY, f64::min);
        assert!(near <= r_tool + 0.01, "rest at {w:?}: {near}");
    }
    // #7785: shown and simulated, never posted. The stock simulation and
    // the playback judge the V2 path: no gouge cell.
    let sim = simulate_document(&world).expect("the simulation judges the V2 path");
    assert_eq!(sim.dev.gouge_cells, 0, "the simulation finds a gouge of the V2 path");
    PlaySeed::gather(&world, true, 20_000.0).expect("the playback reads the V2 path");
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

#[test]
fn v2_contour_of_a_pocket_that_nothing_roughed_is_refused_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(None, pocket_block());
    set_planner_choice(&world, true);
    let Err(e) = GenerateOperation::new(&world, OP) else { panic!("an uncleared wall is refused") };
    assert!(e.to_string().contains("V2 contour needs the wall roughed first"), "{e}");
    assert!(cached(&world).is_none(), "a refusal leaves no toolpath");
}

#[test]
fn v2_contour_of_a_pocket_roughed_only_by_a_smaller_end_mill_is_refused_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    // A 4 mm roughing pass, read with this 6 mm tool's radius, would show
    // more of the wall cleared than was cut: it is not read as cleared.
    let (world, _h) = pocket_job(Some("EM-0400-2FL"), pocket_block());
    set_planner_choice(&world, true);
    let Err(e) = GenerateOperation::new(&world, OP) else { panic!("a wall that only a smaller tool roughed is refused") };
    // The pass is not read at all: read with the larger radius, it would
    // seem to cut into the leave (a refusal for a different cause).
    let why = "V2 contour needs the wall roughed first: no earlier operation of this setup with a flat end mill of 6.000 mm";
    assert!(e.to_string().contains(why), "{e}");
    assert!(cached(&world).is_none(), "a refusal leaves no toolpath");
}

/// #7777: each pick option that V2 does not plan yet (#8183: the Ramp and
/// the Helix entry plan, `planner_compare_entry.rs`; #8184: the blends
/// plan, `planner_compare_square.rs`). On the roughed pocket the old planner plans it, and V2 refuses it
/// by name: never a path that drops the option.
#[test]
fn each_pick_option_plans_on_v1_and_is_refused_by_name_on_v2() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    type Edit = fn(&mut OpParams);
    let cases: [(Edit, &str); 1] = [
        (
            |p| {
                if let OpParams::Contour { picks, .. } = p {
                    picks.start = vec![PathPick::xy(Point2::new(POCKET_R, 0.0))];
                }
            },
            "picked start point",
        ),
    ];
    for (edit, name) in cases {
        let mut op = base.clone();
        edit(&mut op.params);
        set_planner_choice(&world, false);
        let v1 = operation::generate(&world, &op, OP);
        assert!(v1.is_ok(), "{name}: the old planner plans it: {:?}", v1.err());
        set_planner_choice(&world, true);
        let Err(why) = operation::generate(&world, &op, OP) else { panic!("{name}: V2 plans a path that drops it") };
        let why = why.to_string();
        assert!(why.contains(name) && why.contains("DEBUGGING V2 PATHS"), "{name}: {why}");
    }
}

/// #7779: under Wear the old planner and V2 each program one span a level,
/// engaged and cancelled on straight leads of the length asked, on the same
/// side, over the centre moves. Under In control V2 programs the part
/// contour (the wall) through the same room law; on this faceted round
/// wall the old planner refuses by name, as its seam is not on a straight
/// cut (V2 starts each lap in the middle of a straight edge).
#[test]
fn v2_contour_under_control_and_wear_programs_the_span_of_the_old_planner_form() {
    use camcraft_app::links::Compensation;
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    for c in [Compensation::Control, Compensation::Wear] {
        let mut op = base.clone();
        if let OpParams::Contour { lead, links, .. } = &mut op.params {
            *lead = Lead::Perpendicular { length: 4.0 };
            links.approach.compensation = c;
        }
        let mut seen = Vec::new();
        for v2 in [false, true] {
            set_planner_choice(&world, v2);
            let planned = operation::generate(&world, &op, OP);
            if c == Compensation::Control && !v2 {
                let why = planned.err().map(|e| e.to_string()).unwrap_or_default();
                assert!(why.contains("control compensation needs the ring seam on a straight run"), "{why}");
                continue;
            }
            let (path, _) = planned.unwrap_or_else(|e| panic!("{c:?}, V2 {v2}: {e}"));
            for s in &path.comps {
                assert_eq!((s.wear, s.radius), (c == Compensation::Wear, 3.0), "{c:?}, V2 {v2}");
                for m in [path.moves[s.first], path.moves[s.last]] {
                    let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
                    assert!(m.arc.is_none() && (len - 4.0).abs() < 1e-6, "{c:?}, V2 {v2}: a straight lead of 4 mm: {m:?}");
                }
                if c == Compensation::Control {
                    for m in &s.programmed[..s.programmed.len() - 1] {
                        let r = m.to.x.hypot(m.to.y);
                        assert!(r <= POCKET_R + 0.01 && r >= POCKET_R * (std::f64::consts::PI / FACETS as f64).cos() - 0.01, "{c:?}, V2 {v2}: on the wall: {m:?}");
                    }
                } else {
                    assert_eq!(s.programmed, path.moves[s.first..=s.last].to_vec(), "{c:?}, V2 {v2}: wear programs the centre moves");
                }
            }
            seen.push((path.comps.len(), path.comps.first().map(|s| s.side)));
        }
        assert!(seen.iter().all(|k| k.0 > 0 && *k == seen[0]), "{c:?}: one span a level on the same side: {seen:?}");
    }
}

/// #7786: 2D Pocket under both planners.
#[path = "planner_compare_pocket.rs"] mod pocket;

/// #7798: 2D Adaptive under both planners.
#[path = "planner_compare_adaptive.rs"] mod adaptive;
