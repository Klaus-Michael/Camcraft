//! #7472: Rotary Parallel's radial stepdown, end to end through the
//! document: the edit command, the generate arm, the kernel's guards
//! and verify. Pinned on the rotary suite's laid bar
//! (`common::rotary_bar`, r 6.2 stock over an r 6 wall and an r 5 neck):
//! - no stepdown is the program it was, move for move and note for
//!   note, after an edit to a stepdown and back;
//! - the laddered program verifies clean on the bar (verify's radial
//!   field law carves the stock move by move, so it judges each level
//!   against the stock the levels before it left);
//! - a stepdown with a stock to leave cuts its levels down to the
//!   allowance, and says so;
//! - picked faces keep each level's cut over the picks;
//! - in a blank 4 mm proud of the neck, a ball with 3.5 mm of flute
//!   strikes its shank on a full-depth pass and never in 1 mm levels; a
//!   flute short of the ball's equator (2 mm) strikes the levels'
//!   scallop ridges, fewer and shallower than one pass, and is blocked;
//! - each refusal the stepdown adds is named: at the command (a depth
//!   not above 0, a cap below 1, a cap with no stepdown) and at the
//!   generate arm (no stock, a radial Top, a tool that must ramp in, a
//!   cap too low for the stock, "Do not touch" items: the one pass
//!   keeps clear of them, the ladder does not read them).
//!
//! Gate map (#7472): covers app::operation, app::commands, sim::verify, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; nothing from vendor binaries.

mod common;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetOperationDoNotTouch, SetStock,
};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{self, DoNotTouch, FeatureSel, GeoSel, OpParams, OpStatus, RadialHeight, RadialSource, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use common::rotary_bar::{laid, laid_at, params, world_for, Kind, R};
use flecs_ecs::prelude::World;

fn with(stepdown: Option<f64>, max: Option<u32>, leave: f64) -> OpParams {
    let mut p = params(Kind::Parallel);
    let OpParams::RotaryParallel { stepdown: s, max_passes: m, stock_to_leave: l, .. } = &mut p else { unreachable!("Rotary Parallel") };
    (*s, *m, *l) = (stepdown, max, leave);
    p
}

fn edit(world: &World, p: OpParams) {
    let mut h = History::default();
    h.execute(world, EditOperationParams::new(world, "OP", p).expect("edit"));
    h.execute(world, GenerateOperation::new(world, "OP").expect("generate"));
}

/// The arm's refusal of `p`, set on the op by edit (the door passes it).
fn refused(world: &World, p: OpParams) -> String {
    let mut h = History::default();
    h.execute(world, EditOperationParams::new(world, "OP", p).expect("edit"));
    GenerateOperation::new(world, "OP").map(|_| ()).expect_err("refused").to_string()
}

fn cache(world: &World) -> camcraft_app::schema::Toolpath {
    model::find_by_name(world, "OP").and_then(|e| model::toolpath_of(world, &e)).expect("cached")
}

fn status(world: &World) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, "OP").expect("op"))
}

/// A world with the laid bar, `tool` on the rack, `stock` (if any) and
/// "OP" created with `p` (not generated).
fn world_with(tool: camcraft_app::tools::Tool, stock: Option<(f64, f64, f64)>, mesh: Vec<camcraft_app::geometry::Triangle>, p: OpParams) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if let Some((d, h_len, x0)) = stock {
        let loc = Location { pos: Point3::new(x0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
        h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: d, height: h_len }, loc).expect("stock"));
    }
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(mesh)));
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("bar".into()), p).expect("create"));
    world
}

fn ball() -> camcraft_app::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball")
}

#[test]
fn no_stepdown_is_the_program_it_was() {
    let world = world_for(Kind::Parallel);
    let before = cache(&world).path;
    edit(&world, with(Some(0.5), None, 0.0));
    assert_eq!(status(&world), OpStatus::Ok, "the bar roughs in levels");
    let laddered = cache(&world).path;
    assert_ne!(laddered.moves, before.moves, "a stepdown cuts levels");
    assert!(laddered.notes.iter().any(|n| n.contains("Rotary Parallel: radial stepdown 0.500 mm")), "{:?}", laddered.notes);
    edit(&world, with(None, None, 0.0));
    let after = cache(&world).path;
    assert_eq!(after.moves, before.moves, "no stepdown is the program it was, move for move");
    assert_eq!(after.notes, before.notes, "and note for note");
}

#[test]
fn the_laddered_program_verifies_clean_on_the_bar() {
    let world = world_for(Kind::Parallel);
    edit(&world, with(Some(0.5), None, 0.0));
    assert_eq!(status(&world), OpStatus::Ok, "the ladder generates fresh");
    let c = cache(&world);
    let blocking: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "each level verifies against the stock the levels before it left: {blocking:?}");
    assert!(c.path.notes.iter().any(|n| n.contains("levels, held outside radii")), "{:?}", c.path.notes);
}

#[test]
fn a_stepdown_with_a_stock_to_leave_steps_down_to_the_allowance() {
    let world = world_for(Kind::Parallel);
    edit(&world, with(Some(0.5), Some(10), 0.3)); // 5.2 mm to the end faces: 10 levels
    assert_eq!(status(&world), OpStatus::Ok, "the ladder over a stock to leave generates fresh");
    let c = cache(&world);
    let blocking: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "{blocking:?}");
    let notes = &c.path.notes;
    assert!(notes.iter().any(|n| n.contains("the part at 0.300 mm")), "the last level stands the allowance off: {notes:?}");
    assert!(notes.iter().any(|n| n.contains("radial stepdown 0.500 mm")), "{notes:?}");
}

#[test]
fn picked_faces_keep_each_level_over_the_picks() {
    let world = world_for(Kind::Parallel);
    let e = model::find_by_name(&world, "bar").expect("bar");
    let fs = model::features_of(&world, &e).expect("features");
    let tris = model::facets_of(&world, &e).expect("facets");
    // The neck's side strips (stations 2..16).
    let picks: Vec<GeoSel> = fs
        .faces
        .iter()
        .filter(|f| {
            let xs = f.facets.iter().flat_map(|&i| {
                let t = tris[i as usize];
                [t.a.x, t.b.x, t.c.x]
            });
            let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(x), h.max(x)));
            lo >= 2.0 - 1e-6 && hi <= 16.0 + 1e-6 && hi - lo > 1.0
        })
        .map(|f| GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert!(!picks.is_empty(), "the neck has side strips");
    let op_e = model::find_by_name(&world, "OP").expect("op");
    let mut op = model::operation_of(&world, &op_e).expect("operation");
    op.src = SrcRef::Selection(picks);
    op.params = with(Some(0.5), None, 0.0);
    let (path, warns) = operation::generate(&world, &op, "").expect("the picked neck roughs in levels");
    assert!(path.notes.iter().any(|n| n.contains("radial stepdown 0.500 mm")), "{:?}", path.notes);
    let xs: Vec<f64> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.x + R * m.axis.map_or(0.0, |a| a[0])).collect();
    assert!(!xs.is_empty(), "the neck is cut");
    for x in xs {
        assert!((2.0 - 1e-3..=16.0 + 1e-3).contains(&x), "a cut at station {x} is off the picked neck (2..16)");
    }
    let blocking: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "{blocking:?}");
}

/// The shank and holder strikes verify reads: (count, deepest mm).
fn shank_strikes(world: &World) -> (usize, f64) {
    cache(world).warnings.iter().fold((0, 0.0), |(n, worst), w| match w {
        Warning::ShankHit { short_mm, .. } => (n + 1, f64::max(worst, *short_mm)),
        Warning::HolderHit { .. } => (n + 1, worst),
        _ => (n, worst),
    })
}

/// "OP" on the laid bar, generated with `p`, under the ball with
/// `flute` mm of flute on a d6 shank, in a d18 blank of `len` mm from
/// station `x0`: 4 mm of stock over the d10 neck.
fn deep(flute: f64, (len, x0): (f64, f64), p: OpParams) -> World {
    let mut tool = ball();
    tool.flute_len = flute;
    tool.shank_d = 6.0;
    let world = world_with(tool, Some((18.0, len, x0)), laid_at(72), p);
    let mut h = History::default();
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

#[test]
fn the_levels_clear_the_shank_where_a_full_depth_pass_strikes_it() {
    // The arm-level twin of the kernel's pin: 3.5 mm of flute (past the
    // ball's equator) in 4 mm of stock, in a blank that ends with the
    // bar. One pass buries the shank; 1 mm levels, top first, never
    // do, and the whole program verifies clean.
    let full = shank_strikes(&deep(3.5, (32.0, -16.0), with(None, None, 0.0)));
    assert!(full.0 > 50, "a full-depth pass strikes the shank: {full:?}");
    let world = deep(3.5, (32.0, -16.0), with(Some(1.0), None, 0.0));
    assert_eq!(status(&world), OpStatus::Ok, "the ladder generates fresh");
    assert_eq!(shank_strikes(&world), (0, 0.0), "against {full:?} on one full-depth pass");
    let blocking: Vec<_> = cache(&world).warnings.into_iter().filter(Warning::blocks_post).collect();
    assert!(blocking.is_empty(), "{blocking:?}");
}

#[test]
fn a_flute_short_of_the_ball_still_strikes_less_and_shallower_in_levels() {
    // 2 mm of flute on a r 3 ball: the d6 shank starts below the ball's
    // equator, so it rides wider than the ball and strikes the scallop
    // ridges each level leaves - fewer and shallower than one pass, and
    // each one still blocks the post.
    let (full_n, full_worst) = shank_strikes(&deep(2.0, (14.0, 2.0), with(None, None, 0.0)));
    assert!(full_n > 0, "a full-depth pass in 4 mm of stock strikes the shank above 2 mm of flute");
    let world = deep(2.0, (14.0, 2.0), with(Some(1.0), None, 0.0));
    assert_eq!(status(&world), OpStatus::Ok, "the ladder generates fresh");
    let (n, worst) = shank_strikes(&world);
    assert!(n * 2 < full_n, "levels: {n} strikes, {worst:.3} mm deep; full depth: {full_n}, {full_worst:.3} mm");
    assert!(worst < full_worst - 0.5, "levels strike shallower: {worst:.3} vs {full_worst:.3}");
    let c = cache(&world);
    assert!(c.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. }) && w.blocks_post()), "each strike blocks the post");
    let notes = c.path.notes;
    assert!(notes.iter().any(|t| t.contains("radial stepdown 1.000 mm") && t.contains("8 levels")), "{notes:?}");
}

#[test]
fn a_stepdown_that_is_no_depth_and_a_zero_cap_are_refused_by_name() {
    let world = world_for(Kind::Parallel);
    for (p, why) in [
        (with(Some(0.0), None, 0.0), "stepdown must be greater than 0"),
        (with(Some(-1.0), None, 0.0), "stepdown must be greater than 0"),
        (with(Some(1.0), Some(0), 0.0), "max_passes must be 1 or more"),
        (with(None, Some(3), 0.0), "max_passes caps the stepdown's levels"),
    ] {
        let Err(e) = EditOperationParams::new(&world, "OP", p) else { panic!("{why}: must be refused at the command") };
        assert!(e.to_string().contains(why), "{e}");
    }
}

#[test]
fn the_generate_arm_names_each_refusal_of_the_stepdown() {
    // No stock: the ladder has no top to start from.
    let world = world_with(ball(), None, laid(), with(Some(0.5), None, 0.0));
    let err = GenerateOperation::new(&world, "OP").map(|_| ()).expect_err("refused").to_string();
    assert!(err.contains("a stepdown needs the setup's stock"), "{err}");
    let world = world_for(Kind::Parallel);
    // A stated radial Top: the ladder reads its own top from the stock.
    let mut p = with(Some(0.5), None, 0.0);
    let OpParams::RotaryParallel { top_r, .. } = &mut p else { unreachable!() };
    *top_r = Some(RadialHeight::of(RadialSource::Absolute, 6.0));
    assert!(refused(&world, p).contains("a stepdown reads its top from the stock's radius"));
    // A cap below the levels the stock needs: refused, never cut in fewer.
    let why = refused(&world, with(Some(0.25), Some(1), 0.0));
    assert!(why.contains("but max passes is 1 - raise max passes or the stepdown"), "{why}");
    // A tool that is not centre-cutting must ramp in; the levels enter
    // along the radius, so the stepdown refuses it by name.
    let mut tool = ball();
    tool.center_cutting = false;
    let world = world_with(tool, Some((12.4, 32.0, -16.0)), laid(), with(Some(0.5), None, 0.0));
    let err = GenerateOperation::new(&world, "OP").map(|_| ()).expect_err("refused").to_string();
    assert!(err.contains("it needs a centre-cutting ball"), "{err}");
}

#[test]
fn do_not_touch_with_a_stepdown_is_refused_by_name_and_the_one_pass_keeps_it() {
    // #7493: the one pass keeps clear of "Do not touch" items; the
    // ladder does not read them, so a stepdown with any is refused by
    // name, pointing to the one pass - never a level cut through them.
    let world = world_for(Kind::Parallel);
    let e = model::find_by_name(&world, "bar").expect("bar");
    let tris = model::facets_of(&world, &e).expect("facets");
    let on_cap = |i: &u32| [tris[*i as usize].a, tris[*i as usize].b, tris[*i as usize].c].iter().all(|p| (p.x - 16.0).abs() < 1e-6);
    let feats = model::features_of(&world, &e).expect("features");
    let cap = feats.faces.iter().find(|f| !f.facets.is_empty() && f.facets.iter().all(on_cap)).expect("the neck's end cap");
    let dnt = DoNotTouch { clearance: 0.5, picks: vec![GeoSel { entity: "bar".into(), feature: FeatureSel::Face(cap.id) }] };
    History::default().execute(&world, SetOperationDoNotTouch::new(&world, "OP", dnt).expect("the kind takes 'Do not touch'"));
    edit(&world, with(None, None, 0.0));
    assert!(!cache(&world).path.moves.is_empty(), "with no stepdown the one pass plans clear of the item");
    let why = refused(&world, with(Some(0.5), None, 0.0));
    assert!(why.contains("Rotary Parallel: a stepdown is not read against \"Do not touch\" items ("), "{why}");
    assert!(why.contains("or leave the stepdown empty: the one pass keeps clear of them"), "{why}");
}
