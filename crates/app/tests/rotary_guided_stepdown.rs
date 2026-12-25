//! #7471 (slice 2): Rotary Guided's radial stepdown, end to end through
//! the document: the edit command, the generate arm, the kernel's guards
//! and verify. Pinned on the rotary suite's laid bar
//! (`common::rotary_bar`: wall r6 over x -16..-2, a shoulder cone to
//! x 2, the neck r5 to x 16, in a d12.4 bar stock):
//! - no stepdown is the program it was, move for move and note for
//!   note, after an edit to a stepdown and back;
//! - the laddered program verifies clean on the bar (verify's radial
//!   field law judges each level against the stock the levels before
//!   it left), and the notes give the levels and the stepdown;
//! - with a stock to leave and a protected end cap ("Do not touch"),
//!   every ball centre of every level and join keeps the ball plus the
//!   allowance off the part and the ball plus the clearance plus the
//!   allowance off the cap, and the post gate finds nothing;
//! - under a lateral shift on the stated axis, the ladder generates and
//!   verifies clean;
//! - a lead or lag, a tangential lead (#6762), a ball that is not centre
//!   cutting, and a setup with no stock are refused by name at generate,
//!   never cut thinner;
//! - a stepdown that is not above 0, a max passes below 1, and a max
//!   passes with no stepdown to cap are refused by name at the command.
//!
//! Gate map (#7471): covers app::operation, app::commands, sim::verify, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; nothing from vendor binaries.

mod common;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetOperationDoNotTouch, SetStock,
};
use camcraft_app::geometry::{feature::Features, quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, DoNotTouch, FeatureSel, GeoSel, OpParams, OpStatus};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::dist_seg_tri;
use camcraft_app::tools::catalog;
use common::rotary_bar::{guide_picks, laid_at, world_for, world_for_stated, Kind, BAR_R, HALF_L, R};
use flecs_ecs::prelude::World;

const CLEAR: f64 = 0.5;
const LEAVE: f64 = 0.3;

fn op_params(world: &World) -> OpParams {
    let e = model::find_by_name(world, "OP").expect("op");
    model::operation_of(world, &e).expect("operation").params
}

/// The op's params with `f` applied to its Rotary Guided fields.
fn edited(world: &World, f: impl FnOnce(&mut Option<f64>, &mut Option<u32>, &mut f64, &mut f64, &mut f64)) -> OpParams {
    let mut p = op_params(world);
    let OpParams::RotaryGuided { stepdown, max_passes, stock_to_leave, lateral_shift, lead_deg, .. } = &mut p else {
        unreachable!("Rotary Guided")
    };
    f(stepdown, max_passes, stock_to_leave, lateral_shift, lead_deg);
    p
}

fn with_stepdown(world: &World, step: Option<f64>, max: Option<u32>) -> OpParams {
    edited(world, |s, m, _, _, _| (*s, *m) = (step, max))
}

fn edit(world: &World, p: OpParams) {
    let mut h = History::default();
    h.execute(world, EditOperationParams::new(world, "OP", p).expect("edit"));
    h.execute(world, GenerateOperation::new(world, "OP").expect("generate"));
}

fn cache(world: &World) -> camcraft_app::schema::Toolpath {
    model::find_by_name(world, "OP").and_then(|e| model::toolpath_of(world, &e)).expect("cached")
}

fn status(world: &World) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, "OP").expect("op"))
}

/// The generation's refusal, in its own words.
fn refusal(world: &World) -> String {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    match operation::generate(world, &op, "OP") {
        Ok((path, _)) => panic!("generated {} moves, not refused", path.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The generated program; verify's blocking findings must be none.
fn generated(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    let (path, warns) = operation::generate(world, &op, "OP").unwrap_or_else(|e| panic!("generates: {e}"));
    let blocking: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "verify is silent: {blocking:?}");
    path
}

/// Every ball centre along the program: each posed move's end, and ten
/// points on the straight chord from the centre before.
fn centres(path: &Toolpath) -> Vec<(MoveKind, Point3)> {
    let mut out = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let Some(a) = m.axis else { continue };
        let c = Point3::new(m.to.x + a[0] * R, m.to.y + a[1] * R, m.to.z + a[2] * R);
        if let Some(p) = prev {
            for i in 1..10 {
                let t = f64::from(i) / 10.0;
                out.push((m.kind, Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t)));
            }
        }
        out.push((m.kind, c));
        prev = Some(c);
    }
    out
}

fn nearest(c: Point3, tris: &[Triangle]) -> f64 {
    tris.iter().map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min)
}

fn features(world: &World) -> std::sync::Arc<Features> {
    let e = model::find_by_name(world, "bar").expect("bar");
    model::features_of(world, &e).expect("features")
}

/// The neck's end cap at x 16, with its facets.
fn end_cap(world: &World) -> (GeoSel, Vec<Triangle>) {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    let mut caps: Vec<(GeoSel, Vec<Triangle>)> = features(world)
        .faces
        .iter()
        .filter_map(|f| {
            let ts: Vec<Triangle> = f.facets.iter().map(|&i| tris[i as usize]).collect();
            (!ts.is_empty() && ts.iter().all(|t| [t.a, t.b, t.c].iter().all(|p| (p.x - 16.0).abs() < 1e-6)))
                .then(|| (GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) }, ts))
        })
        .collect();
    assert_eq!(caps.len(), 1, "one end cap");
    caps.remove(0)
}

#[test]
fn no_stepdown_is_the_program_it_was() {
    let world = world_for(Kind::Guided);
    let before = cache(&world).path;
    edit(&world, with_stepdown(&world, Some(0.5), None));
    assert_eq!(status(&world), OpStatus::Ok, "the bar roughs in levels");
    let laddered = cache(&world).path;
    assert_ne!(laddered.moves, before.moves, "a stepdown cuts levels");
    assert!(laddered.notes.iter().any(|n| n.contains("radial stepdown 0.500 mm")), "{:?}", laddered.notes);
    edit(&world, with_stepdown(&world, None, None));
    let after = cache(&world).path;
    assert_eq!(after.moves, before.moves, "no stepdown is the program it was, move for move");
    assert_eq!(after.notes, before.notes, "and note for note");
}

/// The arm's ladder runs verify through the document. On this bar's
/// 1.2 mm of stock a full-depth pass is clean too: the shank strike that
/// the levels clear is pinned on deeper stock by the kernel's
/// `rotary_guided::stepdown_shank` (slice 1).
#[test]
fn the_laddered_program_verifies_clean_on_the_bar_and_names_its_levels() {
    let world = world_for(Kind::Guided);
    edit(&world, with_stepdown(&world, Some(0.5), None));
    assert_eq!(status(&world), OpStatus::Ok, "the ladder generates fresh");
    let c = cache(&world);
    let blocking: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "each level verifies against the stock the levels before it left: {blocking:?}");
    // 1.2 mm of stock over the d10 neck: 3 levels, the last one the part.
    let says = |what: &str| c.path.notes.iter().any(|n| n.contains(what));
    assert!(says("radial stepdown 0.500 mm") && says("3 levels"), "{:?}", c.path.notes);
    // A cap below the levels the stock needs is refused by name, never
    // cut in fewer, deeper levels.
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "OP", with_stepdown(&world, Some(0.5), Some(2))).expect("a cap"));
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided") && why.contains("needs 3 levels, but max passes is 2"), "{why}");
}

/// The arm hands the operation's "Do not touch" items and its stock to
/// leave to the ladder (`rotary_guided_ladder_avoiding`): every centre
/// of every level and join keeps the clearance plus the allowance from
/// the protected cap, every feed centre keeps the ball plus the
/// allowance off the part, and the live post gate finds nothing.
#[test]
fn the_ladder_keeps_the_stock_to_leave_and_clear_of_do_not_touch() {
    let world = world_for(Kind::Guided);
    edit(&world, edited(&world, |s, _, leave, _, _| (*s, *leave) = (Some(0.5), LEAVE)));
    let plain = generated(&world);
    let (pick, cap) = end_cap(&world);
    let reach = R + CLEAR + LEAVE;
    assert!(centres(&plain).iter().any(|(_, c)| nearest(*c, &cap) < reach), "the plain ladder comes near the cap");
    let mut h = History::default();
    let dnt = DoNotTouch { clearance: CLEAR, picks: vec![pick] };
    h.execute(&world, SetOperationDoNotTouch::new(&world, "OP", dnt).expect("the rotary kind takes 'Do not touch'"));
    let path = generated(&world);
    let near = centres(&path).into_iter().map(|(_, c)| nearest(c, &cap)).fold(f64::INFINITY, f64::min);
    assert!(near >= reach - 1e-6, "a ball centre stands {near:.4} mm from the cap, inside {reach}");
    let bar = model::facets_of(&world, &model::find_by_name(&world, "bar").expect("bar")).expect("facets");
    let off = centres(&path)
        .into_iter()
        .filter(|(k, _)| *k == MoveKind::Feed)
        .map(|(_, c)| nearest(c, &bar))
        .fold(f64::INFINITY, f64::min);
    assert!(off >= R + LEAVE - 0.01, "a feed centre stands {off:.4} mm off the part, inside the ball plus the allowance");
    let says = |what: &str| path.notes.iter().any(|n| n.contains(what));
    assert!(says("radial stepdown 0.500 mm") && says("stop before 'Do not touch'"), "{:?}", path.notes);
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let problems = operation::avoid::live_avoid_problems(&world);
    assert!(problems.is_empty(), "the post gate finds nothing: {problems:?}");
}

#[test]
fn a_lateral_shift_on_the_stated_axis_ladders_and_verifies_clean() {
    let world = world_for_stated(Kind::Guided);
    edit(&world, edited(&world, |s, _, _, shift, _| (*s, *shift) = (Some(0.5), 0.4)));
    assert_eq!(status(&world), OpStatus::Ok, "the shifted ladder generates fresh");
    let path = generated(&world);
    assert!(path.notes.iter().any(|n| n.contains("radial stepdown 0.500 mm")), "{:?}", path.notes);
}

#[test]
fn a_lead_or_lag_with_a_stepdown_is_refused_by_name() {
    // Rotary Guided poses the tool on the radial only: a lead stated by a
    // file or MCP is the kind's own refusal, with or without a stepdown.
    // This pins that the ladder's path does not bypass that refusal.
    let world = world_for(Kind::Guided);
    let p = edited(&world, |s, _, _, _, lead| (*s, *lead) = (Some(0.5), 5.0));
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("a lead passes the door"));
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided poses the tool on the radial only"), "{why}");
}

/// #7471 with #6762: a tangential lead is proved against the part, never
/// against the stock the levels above left, so a stepdown with a lead is
/// refused by name; the same lead without a stepdown still generates.
#[test]
fn a_tangential_lead_with_a_stepdown_is_refused_by_name() {
    let world = world_for(Kind::Guided);
    let mut p = op_params(&world);
    let OpParams::RotaryGuided { pass_lead, .. } = &mut p else { unreachable!("Rotary Guided") };
    *pass_lead = camcraft_app::multiaxis::RotaryLead::Tangential { radius: 1.5 };
    edit(&world, p.clone());
    assert_eq!(status(&world), OpStatus::Ok, "the lead alone generates");
    let OpParams::RotaryGuided { stepdown, .. } = &mut p else { unreachable!("Rotary Guided") };
    *stepdown = Some(0.5);
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("the door takes both"));
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided: a stepdown proves each level") && why.contains("turn the tangential lead off, or leave the stepdown empty"), "{why}");
}

/// The laid bar and its guide under `tool` (or the BN-0600), with the
/// d12.4 bar stock when `stock` is set, and "OP" seeded with `p`.
fn bar_world(tool: impl FnOnce(&mut camcraft_app::tools::Tool), stock: bool, p: OpParams) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let mut t = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    tool(&mut t);
    h.execute(&world, AddTool::new(&world, "BN-0600", t).expect("tool"));
    if stock {
        let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
        let s = SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * BAR_R, height: 2.0 * HALF_L }, loc);
        h.execute(&world, s.expect("bar stock"));
    }
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    let op = CreateOperation::new(&world, "OP", "BN-0600", guide_picks(&world), p);
    h.execute(&world, op.expect("create"));
    world
}

fn laddered() -> OpParams {
    let mut p = common::rotary_bar::params(Kind::Guided);
    let OpParams::RotaryGuided { stepdown, .. } = &mut p else { unreachable!("Rotary Guided") };
    *stepdown = Some(0.5);
    p
}

#[test]
fn a_ball_that_is_not_centre_cutting_is_refused_by_name() {
    let world = bar_world(|t| t.center_cutting = false, true, laddered());
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided") && why.contains("this ball is not centre cutting"), "{why}");
}

#[test]
fn a_setup_with_no_stock_is_refused_by_name() {
    let world = bar_world(|_| {}, false, laddered());
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided: a stepdown needs the setup's stock"), "{why}");
}

#[test]
fn a_stepdown_that_is_no_depth_and_a_zero_cap_are_refused_by_name() {
    let world = world_for(Kind::Guided);
    for (p, why) in [
        (with_stepdown(&world, Some(0.0), None), "stepdown must be greater than 0"),
        (with_stepdown(&world, Some(-1.0), None), "stepdown must be greater than 0"),
        (with_stepdown(&world, Some(1.0), Some(0)), "max_passes must be 1 or more"),
        (with_stepdown(&world, None, Some(3)), "max_passes caps the stepdown's levels"),
    ] {
        let Err(e) = EditOperationParams::new(&world, "OP", p) else { panic!("{why}: must be refused at the command") };
        assert!(e.to_string().contains(why), "{e}");
    }
}
