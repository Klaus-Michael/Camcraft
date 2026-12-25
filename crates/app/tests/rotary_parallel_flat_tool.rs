//! #7523 slice 1: Rotary Parallel takes a flat end mill and a bull nose.
//! On a turned bar (R 2.5, a taper to R 2, R 2) the program the app
//! generates is judged by the verifier on the REAL cutter (the posed
//! sweep of #7520) at a tolerance of 0.01 mm, which is also the deepest
//! gouge that law lets pass: no gouge, no "not judged", and the rest -
//! not measured yet for a flat tool - holds the post by name. A saved
//! ball project whose tool is changed to a flat or a bull nose generates
//! again and is refused at the post itself. The options the slice does
//! not prove refuse by name through the app.
//!
//! Provenance: our own fixture (a turned bar with a taper).
//! Gate map (#7523): covers app::operation, sim::verify, motion::multiaxis.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, ChangeTool, CommandError, CreateOperation, GenerateOperation, History, ImportModel, SetOperationDoNotTouch, SetStock,
};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, DoNotTouch, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

mod common;

const N: usize = 48;

/// The bar's closed surface of revolution about x: R 2.5 over 0..4, a
/// taper to R 2 over 4..5.5, R 2 over 5.5..9, both ends capped.
fn turned_bar() -> Vec<Triangle> {
    let ring = |r: f64, x: f64, k: usize| {
        let a = std::f64::consts::TAU * (k % N) as f64 / N as f64;
        Point3::new(x, r * a.cos(), r * a.sin())
    };
    let mut t = Vec::new();
    for (x0, r0, x1, r1) in [(0.0, 2.5, 4.0, 2.5), (4.0, 2.5, 5.5, 2.0), (5.5, 2.0, 9.0, 2.0)] {
        for k in 0..N {
            let (a, b, c, d) = (ring(r0, x0, k), ring(r0, x0, k + 1), ring(r1, x1, k + 1), ring(r1, x1, k));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    for k in 0..N {
        t.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), ring(2.5, 0.0, k + 1), ring(2.5, 0.0, k)));
        t.push(Triangle::new(Point3::new(9.0, 0.0, 0.0), ring(2.0, 9.0, k), ring(2.0, 9.0, k + 1)));
    }
    t
}

/// The rotary suite's own Rotary Parallel settings, changed only where
/// this bar needs it, so a setting added to the kind stays at its rest.
fn params(leave: f64, lead: f64) -> OpParams {
    let mut op = common::rotary_bar::params(common::rotary_bar::Kind::Parallel);
    let OpParams::RotaryParallel { tolerance, stepover, clearance_z, top_z, bottom_z, lead_deg, stock_to_leave, .. } = &mut op else {
        panic!("the suite's Rotary Parallel settings")
    };
    // The stepover sets the passes only: the proof and the verdict read the tolerance.
    (*tolerance, *stepover, *lead_deg, *stock_to_leave) = (0.01, Some(1.5), lead, leave);
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(15.0), Height::fixed(2.6), Height::fixed(-2.6));
    op
}

fn catalog_tool(name: &str) -> camcraft_app::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// The catalog tool at half its size (a 3 mm cutter): what a program costs
/// to prove grows with the cutter and the bar.
fn half(name: &str) -> camcraft_app::tools::Tool {
    let mut t = catalog_tool(name);
    (t.diameter, t.corner_r, t.shank_d) = (0.5 * t.diameter, 0.5 * t.corner_r, 0.5 * t.shank_d);
    t
}

/// A bar with `op` on it, cut with the catalog `tool` at half size, not generated: a
/// coaxial round blank a hair over the part, laid along x, no longer than it.
fn job(tool: &str, op: OpParams, bar: Vec<Triangle>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, tool, half(tool)).expect("tool"));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 5.2, height: 9.0 }, loc).expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar)));
    h.execute(&world, CreateOperation::new(&world, "OP", tool, SrcRef::Entity("bar".into()), op).expect("create"));
    world
}

/// Generates the job: the cached program, or the generator's refusal in
/// its own words.
fn generate(world: &World) -> Result<Toolpath, String> {
    match GenerateOperation::new(world, "OP") {
        Ok(g) => History::default().execute(world, g),
        Err(CommandError::Machining(msg)) => return Err(msg),
        Err(e) => panic!("{e:?}"),
    }
    let e = model::find_by_name(world, "OP").expect("op");
    assert_eq!(operation::status_of(world, &e), OpStatus::Ok);
    Ok(model::toolpath_of(world, &e).expect("cached"))
}

fn run(tool: &str, op: OpParams) -> Result<Toolpath, String> {
    generate(&job(tool, op, turned_bar()))
}

fn generated(tool: &str) -> Toolpath {
    run(tool, params(0.0, 0.0)).unwrap_or_else(|e| panic!("{tool} generates: {e}"))
}

/// The verifier judged the real cutter: no gouge, nothing "not judged",
/// and the only blocking finding is the rest it does not measure yet.
fn judged_clean_and_held(c: &Toolpath, tool: &str) {
    let gouge: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })).collect();
    assert!(gouge.is_empty(), "{tool}: the real cutter gouges: {gouge:?}");
    let unjudged: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::EnvelopeUnjudged { .. })).collect();
    assert!(unjudged.is_empty(), "{tool}: the program is read, not skipped: {unjudged:?}");
    assert!(c.warnings.iter().any(|w| matches!(w, Warning::RestUnjudged { .. }) && w.blocks_post()), "{tool}: the rest holds the post: {:?}", c.warnings);
    let other: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post() && !matches!(w, Warning::RestUnjudged { .. })).collect();
    assert!(other.is_empty(), "{tool}: no other blocking finding: {other:?}");
    assert!(c.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 500, "{tool}: the passes cut");
}

#[test]
fn a_flat_end_mill_finishes_the_turned_bar_judged_on_its_real_shape() {
    let c = generated("EM-0600-4FL");
    judged_clean_and_held(&c, "EM-0600-4FL");
    assert!(c.path.notes.iter().any(|n| n.contains("cut with a flat end mill")), "{:?}", c.path.notes);
}

#[test]
fn a_bull_nose_finishes_the_turned_bar_judged_on_its_real_shape() {
    let c = generated("BB-0600-R1");
    judged_clean_and_held(&c, "BB-0600-R1");
    assert!(c.path.notes.iter().any(|n| n.contains("cut with a bull-nose tool")), "{:?}", c.path.notes);
}

/// The post of a flat or bull-nose program is refused by name, on the
/// project a ball was saved with: its tool is changed, the operation
/// generated again and the setup posted.
#[test]
fn a_flat_or_bull_nose_program_is_held_at_the_post() {
    let saved = include_str!("fixtures/rotary_parallel_pre_7409.camproj");
    for tool in ["EM-0600-4FL", "BB-0600-R1"] {
        let world = new_world();
        camcraft_app::project::open(&world, saved).expect("the saved project opens");
        let op = model::find_by_name(&world, "OP").expect("op");
        let name = model::operation_of(&world, &op).expect("operation").tool;
        let mut h = History::default();
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("the ball"));
        camcraft_app::posting::post_setup_unwritten(&world).expect("the ball posts");
        h.execute(&world, ChangeTool::new(&world, &name, catalog_tool(tool)).expect("tool change"));
        let c = generate(&world).expect("the seated program");
        judged_clean_and_held(&c, tool);
        let e = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("held");
        assert!(e.contains("flat or bull-nose rest unmeasured"), "{tool}: {e}");
    }
}

fn refusal(tool: &str, op: OpParams) -> String {
    refused(&job(tool, op, turned_bar()))
}

fn refused(world: &World) -> String {
    generate(world).map(|c| c.path.moves.len()).expect_err("a refusal by name")
}

/// A bar of elliptical section (2.5 x 2 mm) on a stated axis: the ball
/// gets the wrap passes there, a flat tool a refusal.
#[test]
fn a_part_that_is_not_round_is_refused_by_name_through_the_app() {
    let round = turned_bar();
    let oval = |p: Point3| Point3::new(p.x, p.y, 0.8 * p.z);
    let bar: Vec<Triangle> = round.iter().map(|t| Triangle::new(oval(t.a), oval(t.b), oval(t.c))).collect();
    let mut op = params(0.0, 0.0);
    if let OpParams::RotaryParallel { stated_axis, .. } = &mut op {
        *stated_axis = Some([1.0, 0.0, 0.0]);
    }
    let msg = refused(&job("EM-0600-4FL", op, bar));
    assert!(msg.contains("Rotary Parallel with a flat end mill: a part that is not round"), "{msg}");
}

#[test]
fn a_do_not_touch_item_is_refused_by_name_through_the_app() {
    let world = job("BB-0600-R1", params(0.0, 0.0), turned_bar());
    let bar = model::find_by_name(&world, "bar").expect("bar");
    let face = model::features_of(&world, &bar).expect("features").faces.first().expect("a face").id;
    let picks = vec![GeoSel { entity: "bar".into(), feature: FeatureSel::Face(face) }];
    let dnt = DoNotTouch { clearance: 0.5, picks };
    History::default().execute(&world, SetOperationDoNotTouch::new(&world, "OP", dnt).expect("the kind takes the items"));
    let msg = refused(&world);
    assert!(msg.contains("Rotary Parallel with a bull-nose tool: \"Do not touch\" items"), "{msg}");
}

#[test]
fn a_stock_to_leave_with_a_flat_end_mill_is_refused_by_name() {
    let msg = refusal("EM-0600-4FL", params(0.2, 0.0));
    assert!(msg.contains("Rotary Parallel with a flat end mill: a stock to leave"), "{msg}");
}

#[test]
fn a_lead_angle_with_a_bull_nose_is_refused_by_name() {
    let msg = refusal("BB-0600-R1", params(0.0, 5.0));
    assert!(msg.contains("Rotary Parallel with a bull-nose tool: a lead or lag angle"), "{msg}");
}

/// #7479 meets #7523: the pass lead #7479 added to Rotary Parallel is
/// proven for a ball only, so a flat or bull-nose tool with one set is
/// refused by the flat-tool law's own message, never cut with a lead.
#[test]
fn a_pass_lead_with_a_flat_or_bull_nose_tool_is_refused_by_name() {
    for (tool, says) in [("EM-0600-4FL", "a flat end mill"), ("BB-0600-R1", "a bull-nose tool")] {
        let mut op = params(0.0, 0.0);
        let OpParams::RotaryParallel { pass_lead, .. } = &mut op else { unreachable!() };
        *pass_lead = camcraft_app::multiaxis::RotaryLead::Tangential { radius: 1.0 };
        let msg = refusal(tool, op);
        assert!(msg.contains(&format!("Rotary Parallel with {says}: a pass lead")), "{tool}: {msg}");
    }
}
