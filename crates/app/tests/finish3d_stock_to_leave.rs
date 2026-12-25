//! #8072: 3D Finish stock to leave with a ball-nose. The path planned for
//! the ball grown by `s` keeps the real ball `s` off the model: measured
//! by the exact distance of the path's ball centres to the model facets,
//! on convex, steep, concave and flat ground and on the vertical side
//! walls of a self-made part. Verify judges the part grown by `s`.
//!
//! Provenance: our own generated part (a dome and a round groove on a
//! slab); no vendor material, no user file.
//!
//! Gate map: covers app::operation (generate's Finish3D arm, finish3d_tool,
//! rotary_law, types::sane, params digest), app::project (params),
//! camcraft_motion::finishing3d (leave), camcraft_sim::verify (finish),
//! app::posting.

use flecs_ecs::prelude::World;

#[path = "finish3d_stock_to_leave/measure.rs"]
mod measure;
use measure::{Ground, centre_segments, part, small_part, stock_on, thinnest};

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::{self, Mode, ToolGeom, VerifyContext, Warning};
use camcraft_app::world::new_world;

const HALF: &str = "T1 BALL 1/2";
const QUARTER: &str = "T2 BALL 1/4";
const TOL: f64 = 0.05;
const LEAVE: f64 = 0.3;

fn ball(d: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "BN-1200-2FL").or_else(|| catalog().into_iter().next()).map(|(_, t)| t).expect("catalog tool");
    Tool { kind: ToolKind::BallNose, diameter: d, flutes: Some(2), flute_len: 30.0, shank_d: d, shank_len: 40.0, holder_d: 44.0, holder_len: 35.0, corner_r: 0.0, nose_radius: 0.0, tip_angle: 0.0, rpm: 10000.0, ..base }
}

fn world() -> (World, History) {
    // A box blank 60 x 30 x 22 standing on the part's base.
    world_of(part(), (60.0, 30.0, 22.0))
}

fn world_of(part: Mesh, (dx, dy, dz): (f64, f64, f64)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", part));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, HALF, ball(12.7)).expect("1/2 ball"));
    h.execute(&world, AddTool::new(&world, QUARTER, ball(6.35)).expect("1/4 ball"));
    (world, h)
}

fn finish(pattern: FinishPattern, leave: f64) -> OpParams {
    OpParams::Finish3D {
        pattern,
        direction_angle: 0.0,
        stepover: None,
        tolerance: TOL,
        chord_tolerance: None,
        holder_tilt: None,
        boundary_pass: false,
        boundary_feed: None,
        stock_to_leave: leave,
        clearance_z: Height::fixed(40.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(21.0),
        bottom_z: Height::fixed(2.0),
        feed: 1500.0,
        plunge_feed: 500.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown: None,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn op(tool: &str, params: OpParams) -> Operation {
    Operation { tool: tool.into(), src: SrcRef::Entity("PART".into()), params, stamp: None, setup: None, area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None }
}

fn generate(world: &World, tool: &str, params: OpParams) -> (Toolpath, Vec<Warning>) {
    match operation::generate(world, &op(tool, params), "Finish") {
        Ok(v) => v,
        Err(e) => panic!("3D Finish must generate: {e}"),
    }
}

/// The 1/4 in ball leaving 0.3: never thinner than `s - tol` anywhere,
/// and on convex, steep and concave ground never thicker than
/// `s + tol + scallop`; verify reads neither the allowance as rest nor
/// as a gouge.
#[test]
fn a_ball_leaves_its_allowance_on_convex_steep_and_concave_ground() {
    let (world, _h) = world();
    let r = 6.35 * 0.5;
    let (path, warns) = generate(&world, QUARTER, finish(FinishPattern::Parallel, LEAVE));
    assert!(!warns.iter().any(Warning::blocks_post), "verify must judge the allowance, not convict it: {warns:?}");
    assert!(path.notes.iter().any(|n| n.contains("0.300 mm stock to leave")), "{:?}", path.notes);
    let segs = centre_segments(&path, r);
    let thin = thinnest(&segs, &part().facets, r);
    assert!(thin >= LEAVE - TOL, "the path cuts into its allowance: thinnest stock {thin}");
    // The same op leaving nothing: its own cusps are the scallop term.
    let zero = centre_segments(&generate(&world, QUARTER, finish(FinishPattern::Parallel, 0.0)).0, r);
    for g in [Ground::Convex, Ground::Steep, Ground::Concave, Ground::Flat, Ground::Wall] {
        let (lo, hi) = stock_on(&segs, r, g);
        let (lo0, hi0) = stock_on(&zero, r, g);
        eprintln!("{g:?}: stock {lo:.4} .. {hi:.4}; leaving nothing {lo0:.4} .. {hi0:.4}");
        assert!(lo >= LEAVE - TOL, "{g:?}: {lo}");
        // Never thicker than the allowance plus the tolerance plus the
        // pass's own scallop (what the same op leaves cutting to the model).
        assert!(hi <= LEAVE + TOL + hi0.max(TOL) + 0.02, "{g:?}: {hi} (leaving nothing: {hi0})");
    }
}

/// The mutation a reviewer fears: the tip raised by `s` and the radius
/// left alone. On the steep flank the stock is only `s cos(slope)`; the
/// measure above fails it, and verify convicts it against the allowance.
#[test]
fn raising_the_tip_alone_fails_on_the_steep_flank_and_verify_convicts_it() {
    let (world, _h) = world();
    let r = 6.35 * 0.5;
    let (mut path, _) = generate(&world, QUARTER, finish(FinishPattern::Parallel, 0.0));
    for m in &mut path.moves {
        m.from.z += LEAVE;
        m.to.z += LEAVE;
    }
    let segs = centre_segments(&path, r);
    let (lo, _) = stock_on(&segs, r, Ground::Steep);
    assert!(lo < LEAVE - TOL, "a tip-only lift must read thin on the steep flank: {lo}");
    let mesh = part();
    let geom = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 30.0, shank_radius: r, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = |leave: f64| VerifyContext { model: Some(&mesh.facets[..]), tool: &geom, mode: Mode::Envelope, finish_tol: Some(TOL), stock_to_leave: leave, ball_leave: leave, ..Default::default() };
    let gouge = |w: &[Warning]| w.iter().find_map(|w| match w {
        Warning::Envelope { gouge_mm, .. } => Some(*gouge_mm),
        _ => None,
    });
    let mutated = verify::verify(&path, &cx(LEAVE));
    assert!(gouge(&mutated).is_some_and(|g| g > TOL), "verify must convict the tip-only lift against the allowance: {mutated:?}");
    let (good, _) = generate(&world, QUARTER, finish(FinishPattern::Parallel, LEAVE));
    let honest = verify::verify(&good, &cx(LEAVE));
    assert!(gouge(&honest).is_none(), "{honest:?}");
}

/// Every ball pattern honours the allowance (one planning frame for all)
/// or refuses on this part for its own reason, never for the allowance;
/// a flat end mill refuses a non-zero allowance by name.
#[test]
fn every_ball_pattern_honours_the_allowance_and_a_flat_mill_refuses_it() {
    use FinishPattern::*;
    let (world, mut h) = world_of(small_part(), (28.0, 14.0, 17.0));
    let r = 6.35 * 0.5;
    let mesh = small_part();
    for p in [Waterline, Parallel, ParallelMulti, Scallop, Radial, Spiral, Contour, Project, SteepShallow, Flat, Pencil, Corner, Ramp, MorphSpiral, Geodesic, Blend, Morph, Flow] {
        match operation::generate(&world, &op(QUARTER, finish(p, LEAVE)), "Finish") {
            Ok((path, warns)) => {
                let thin = thinnest(&centre_segments(&path, r), &mesh.facets, r);
                eprintln!("{p:?}: thinnest {thin:.4}, blocking {}", warns.iter().filter(|w| w.blocks_post()).count());
                assert!(path.moves.is_empty() || thin >= LEAVE - TOL, "{p:?} cuts into the allowance: {thin}");
                assert!(!warns.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > TOL)), "{p:?}: {warns:?}");
            }
            Err(e) => {
                eprintln!("{p:?}: refused: {e}");
                assert!(!e.to_string().contains("must be 0 or more"), "{p:?}: {e}");
            }
        }
    }
    let flat = Tool { kind: ToolKind::EndMill, corner_r: 0.0, ..ball(6.0) };
    h.execute(&world, AddTool::new(&world, "T3 FLAT", flat).expect("flat"));
    let mut params = finish(Waterline, LEAVE);
    if let OpParams::Finish3D { stepdown, .. } = &mut params {
        *stepdown = Some(1.0);
    }
    match operation::generate(&world, &op("T3 FLAT", params), "Flat finish") {
        Ok(_) => panic!("a flat end mill must refuse a stock to leave"),
        Err(e) => assert!(e.to_string().contains("leaves stock with a ball-nose only"), "{e}"),
    }
}

/// The allowance is a document field: absent from the file at 0 (old
/// projects read unchanged), kept at 0.3, refused negative, and a
/// changed allowance makes the stamp move.
#[test]
fn the_allowance_is_saved_stamped_and_refused_negative() {
    let (world, mut h) = world();
    let src = SrcRef::Entity("PART".into());
    let stamp = |leave: f64| operation::current_stamp(&world, QUARTER, &src, &finish(FinishPattern::Parallel, leave), "S", None);
    assert_ne!(stamp(0.0), stamp(LEAVE));
    assert_ne!(stamp(0.2), stamp(LEAVE));
    assert!(finish(FinishPattern::Parallel, -0.1).stored_refusal().is_some_and(|m| m.contains("must be 0 or more")));
    h.execute(&world, CreateOperation::new(&world, "Zero", QUARTER, src.clone(), finish(FinishPattern::Parallel, 0.0)).expect("op"));
    h.execute(&world, CreateOperation::new(&world, "Semi", QUARTER, src, finish(FinishPattern::Parallel, LEAVE)).expect("op"));
    let file = std::env::temp_dir().join(format!("camcraft-finish-leave-{}.camproj", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    assert_eq!(text.matches("stock_to_leave").count(), 1, "only the non-zero allowance is written");
    let back = new_world();
    camcraft_app::project::load(&back, &file).expect("load");
    let _ = std::fs::remove_file(&file);
    let semi = camcraft_app::model::find_by_name(&back, "Semi").and_then(|e| camcraft_app::model::operation_of(&back, &e)).expect("op");
    assert!(matches!(semi.params, OpParams::Finish3D { stock_to_leave, .. } if stock_to_leave == LEAVE));
}

/// The semi-finish (1/2 in ball, 0.3) and the finish (1/4 in ball, 0)
/// as one program: both verify clean and the program posts; the stock
/// after the first is about 0.3 on open ground, and the second takes it.
#[test]
fn a_semi_finish_then_finish_program_verifies_and_posts() {
    let (world, mut h) = world();
    let src = SrcRef::Entity("PART".into());
    h.execute(&world, CreateOperation::new(&world, "Semi", HALF, src.clone(), finish(FinishPattern::Parallel, LEAVE)).expect("semi"));
    h.execute(&world, CreateOperation::new(&world, "Final", QUARTER, src, finish(FinishPattern::Parallel, 0.0)).expect("final"));
    for name in ["Semi", "Final"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        let e = camcraft_app::model::find_by_name(&world, name).expect("op");
        let tp = camcraft_app::model::toolpath_of(&world, &e).expect("toolpath");
        assert!(!tp.warnings.iter().any(Warning::blocks_post), "{name}: {:?}", tp.warnings);
    }
    let semi = generate(&world, HALF, finish(FinishPattern::Parallel, LEAVE)).0;
    let fin = generate(&world, QUARTER, finish(FinishPattern::Parallel, 0.0)).0;
    let (s1, s2) = (centre_segments(&semi, 6.35), centre_segments(&fin, 3.175));
    for g in [Ground::Convex, Ground::Flat] {
        let (lo1, hi1) = stock_on(&s1, 6.35, g);
        let (lo2, hi2) = stock_on(&s2, 3.175, g);
        eprintln!("{g:?}: after the semi {lo1:.4}..{hi1:.4}, after the finish {lo2:.4}..{hi2:.4}");
        assert!(lo1 >= LEAVE - TOL && hi1 <= LEAVE + 2.0 * TOL + 0.02, "{g:?} semi: {lo1}..{hi1}");
        assert!(lo2 >= -TOL && hi2 <= 2.0 * TOL + 0.02, "{g:?} finish: {lo2}..{hi2}");
    }
    match camcraft_app::posting::post_setup_unwritten(&world) {
        Ok(p) => assert!(p.program.contains("G1") || p.program.contains("G01"), "the program posts moves"),
        Err(e) => panic!("the two-op program must post: {e}"),
    }
}

/// The holder tilt leans the tool about the ball's centre, so a leaning
/// cut keeps the allowance too: the centres are read along each pose.
#[test]
fn a_leaning_tool_keeps_the_allowance() {
    let world = new_world();
    let mut h = History::default();
    // A floor beside a wall that the upright holder would strike.
    let mut t = cube(Point3::new(-30.0, -15.0, 0.0), Point3::new(30.0, 15.0, 10.0)).facets.to_vec();
    t.extend(cube(Point3::new(18.0, -15.0, 10.0), Point3::new(30.0, 15.0, 40.0)).facets.iter().copied());
    let facets = t.clone();
    h.execute(&world, ImportModel::from_mesh("PART", Mesh::from_facets(t)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 30.0, dz: 41.0 }, Location::default()).expect("stock"));
    let short = Tool { flute_len: 10.0, shank_len: 8.0, holder_d: 20.0, ..ball(6.35) };
    h.execute(&world, AddTool::new(&world, QUARTER, short).expect("ball"));
    let r = 6.35 * 0.5;
    let run = |leave: f64| {
        let mut p = finish(FinishPattern::Parallel, leave);
        let OpParams::Finish3D { holder_tilt, direction_angle, waterlines, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p else { panic!("3D Finish") };
        (*holder_tilt, *waterlines) = (Some(60.0), false);
        *direction_angle = 90.0; // along the wall, so the lean turns between lines only
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(60.0), None, Height::fixed(41.0), Height::fixed(10.0));
        let (path, warns) = generate(&world, QUARTER, p);
        let leaning = path.moves.iter().filter(|m| m.axis.is_some_and(|a| a[2] < 0.999)).count();
        let envelope: Vec<Warning> = warns.into_iter().filter(|w| matches!(w, Warning::Envelope { .. })).collect();
        let thin = thinnest(&measure::posed_centres(&path, r), &facets, r);
        eprintln!("leaving {leave}: {leaning} leaning moves, thinnest {thin:.4}, {envelope:?}");
        (leaning, envelope, thin)
    };
    let (bare, kept) = (run(0.0), run(LEAVE));
    assert!(bare.0 > 0 && kept.0 > 0, "the holder makes the tool lean");
    assert!(kept.2 >= LEAVE - TOL, "{}", kept.2);
    assert!(!kept.1.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > 0.0)), "{:?}", kept.1);
    assert_eq!(bare.1.len(), kept.1.len(), "the allowance adds no verdict of its own: {:?} {:?}", bare.1, kept.1);
}

/// The boundary pass around the raster is planned in the same frame.
#[test]
fn the_boundary_pass_keeps_the_allowance() {
    let block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0));
    let (world, _h) = world_of(block.clone(), (20.0, 20.0, 11.0));
    let mut p = finish(FinishPattern::Parallel, LEAVE);
    let OpParams::Finish3D { boundary_pass, stepover, .. } = &mut p else { panic!("3D Finish") };
    (*boundary_pass, *stepover) = (true, Some(1.5));
    let (path, warns) = generate(&world, QUARTER, p);
    assert!(path.notes.iter().any(|n| n.starts_with("3D Finish boundary pass:")), "{:?}", path.notes);
    assert!(!warns.iter().any(Warning::blocks_post), "{warns:?}");
    let thin = thinnest(&centre_segments(&path, 6.35 * 0.5), &block.facets, 6.35 * 0.5);
    assert!((LEAVE - TOL..=LEAVE + TOL).contains(&thin), "{thin}");
}
