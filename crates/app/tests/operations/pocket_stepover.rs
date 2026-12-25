//! #8540: the 2D Pocket holds its stepover to the tool diameter, and a
//! bull-nose tip does not clear that width at the floor: material stands
//! between the passes and nothing says so. The stepover reads the flat at
//! the tip now: the rings take half the flat, the rows take the whole of
//! it, and Auto - which lays the rings of Waterline on a round outline at
//! half a stepover and under (`PocketStrategy::resolve`) - reads the ring
//! limit there and the row limit above it.
//!
//! The fixture is the issue's own harness: the flat plate of
//! `waterline_stepover.rs` (the part's top at Z 10 is the floor, the
//! stock stands to Z 14) and the 0.25 mm grid of the issue's probe.
//!
//! Provenance: the issue's own repro and the measurements of the #8502
//! author; no vendor material.
//!
//! Gate map (#8540): covers app::operation::generate (the 2D Pocket arm),
//! app::operation::waterline_reach, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{PocketStrategy, RestParams, RestSource};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

/// The issue's own params: `seed_params` for the kind, the probe's
/// heights - the floor at the part top Z 10, the start plane at the
/// stock top Z 14.
fn pocket2d(how: PocketStrategy, step: f64) -> OpParams {
    let mut p = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { strategy, stepover, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p
    {
        (*strategy, *stepover, *retract_z) = (how, step, None);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(14.0), Height::fixed(10.0));
    }
    p
}

/// The issue's fixture: the plate of `waterline_stepover.rs` - the part
/// 40 x 30 x 10, the stock to Z 14, the whole-part source (#12: the
/// section is an island and the stock around it the area; the plate's
/// top at Z 10 is the floor the probe reads).
fn job(tool: &str, params: OpParams) -> (World, History) {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -15.0, 0.0), Point3::new(20.0, 15.0, 10.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 14.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "O", tool, SrcRef::Entity("part".into()), params).expect("created; generate judges it"));
    (world, h)
}

/// The round plate of `round_moves` in `waterline_stepover.rs`: a round
/// outline is where Auto lays the rings of Waterline
/// (`PocketStrategy::resolve`).
fn round_job(tool: &str, params: OpParams) -> (World, History) {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::cylinder(28.0, 10.0, 96)));
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 28.0, height: 14.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "O", tool, SrcRef::Entity("part".into()), params).expect("created; generate judges it"));
    (world, h)
}

/// The error of a generate, if any.
fn generated(world: &World) -> Option<String> {
    GenerateOperation::new(world, "O").err().map(|e| e.to_string())
}

/// Nothing posts and no file is written.
fn holds_the_post(world: &World, tag: &str) {
    let out = std::env::temp_dir().join(format!("camcraft-8540-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(world, &out).is_err(), "{tag}: nothing posts");
    assert!(!out.exists(), "{tag}: no file is written");
}

/// The issue's own measurements: a 6 mm bull-nose with a 1 mm corner
/// radius (4 mm flat) leaves 0.859 mm at a 6 mm Zigzag stepover and a
/// Waterline point 3.000 mm from the tool centre at 3 mm. A stepover the
/// tip cannot clear at the floor is refused by name, and nothing posts.
#[test]
fn a_wide_pocket2d_stepover_is_refused_and_does_not_post() {
    // Tool, strategy, stepover, the limit the refusal names, the
    // strategy name in the text.
    let cases: [(&str, PocketStrategy, f64, f64, &str); 4] = [
        ("BB-0600-R1", PocketStrategy::Zigzag, 6.0, 4.0, "Zigzag"),       // the rows over the flat
        ("BB-0600-R1", PocketStrategy::Waterline, 3.0, 2.0, "Waterline"), // the rings over half the flat
        ("BB-0600-R1", PocketStrategy::Auto, 2.5, 2.0, "Auto"),           // Auto at or under half the diameter lays rings
        ("BB-0600-R1", PocketStrategy::Auto, 4.5, 4.0, "Auto"),           // Auto over half the diameter lays rows
    ];
    for (tool, how, step, most, name) in cases {
        let (world, _h) = job(tool, pocket2d(how, step));
        let why = generated(&world)
            .unwrap_or_else(|| panic!("{tool} {how:?} at {step}: the wide stepover was not refused - the operation generated and left material at the floor"));
        let want = format!("stepover {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the {name} strategy");
        assert!(why.contains(&want), "{tool} {how:?} at {step}: {why}");
        holds_the_post(&world, &format!("{tool}-{name}-{step}"));
    }
}

/// The limits do not over-reject: at the limit, and for the rows of a
/// tool that is flat over its whole diameter, the stepover is not what
/// stops the operation. A ball end mill is refused for the 2D Pocket
/// kind, so it carries no case here.
#[test]
fn the_pocket2d_limits_do_not_over_reject() {
    let cases: [(&str, PocketStrategy, f64); 5] = [
        ("BB-0600-R1", PocketStrategy::Zigzag, 4.0),    // the flat at the tip
        ("BB-0600-R1", PocketStrategy::Waterline, 2.0), // half the flat
        ("BB-0600-R1", PocketStrategy::Auto, 2.0),      // the rings at the ring limit
        ("EM-0600-4FL", PocketStrategy::Zigzag, 6.0),   // the square end mill's rows go to its diameter (#8407)
        ("EM-0600-4FL", PocketStrategy::Auto, 3.0),     // Auto at half the diameter reads half the flat
    ];
    for (tool, how, step) in cases {
        let (world, mut h) = job(tool, pocket2d(how, step));
        h.execute(&world, GenerateOperation::new(&world, "O").expect("a stepover within the limit generates"));
        let e = model::find_by_name(&world, "O").expect("op");
        assert!(model::toolpath_of(&world, &e).is_some(), "{tool} {how:?} at {step}: a path is cached");
    }
}

/// The pin the issue's author asks for: on a round outline Auto lays the
/// rings of Waterline at half a stepover and under, so 2.5 mm on the
/// bull-nose stands rings wider than its 2 mm ring limit - refused by
/// name, and the ring limit itself still generates.
#[test]
fn auto_on_a_round_outline_is_refused_over_the_ring_limit() {
    let (world, _h) = round_job("BB-0600-R1", pocket2d(PocketStrategy::Auto, 2.5));
    let why = generated(&world)
        .unwrap_or_else(|| panic!("BB-0600-R1 Auto at 2.5 on a round outline: the wide stepover was not refused - the operation generated and left rings the tip cannot clear"));
    assert!(why.contains("stepover 2.500 mm leaves bands the tool cannot reach (at most 2.000 mm for the Auto strategy"), "{why}");
    holds_the_post(&world, "round-auto-2.5");
    // At the ring limit the rounds still generate.
    let (world, mut h) = round_job("BB-0600-R1", pocket2d(PocketStrategy::Auto, 2.0));
    h.execute(&world, GenerateOperation::new(&world, "O").expect("the ring limit generates on a round outline"));
    let e = model::find_by_name(&world, "O").expect("op");
    assert!(model::toolpath_of(&world, &e).is_some(), "a path is cached");
}

/// The entered previous tool of the rest rows: a 14 mm flat tool roughed
/// the pocket (the pre-read's example), the rest operation is this tool.
fn rest14() -> RestParams {
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter: 14.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.5,
        allowance: 0.0,
    }
}

fn pocket2d_rest(how: PocketStrategy, step: f64) -> OpParams {
    let mut p = pocket2d(how, step);
    if let OpParams::Pocket { rest, .. } = &mut p {
        *rest = Some(rest14());
    }
    p
}

/// The rest rows of the pre-read (comment 8051757864): with rest machining
/// on, `machining2d::rest_strategy` maps Auto to the rings of Waterline at
/// every stepover, so Auto reads the ring limit everywhere. A 3.5 mm
/// stepover on the bull-nose would lay its rings 3.5 mm apart against the
/// 2 mm ring limit and leave a post; on the square end mill the same
/// stepover over the 3 mm ring limit leaves the same. Without rest the
/// stepover lays the rows of the square end mill, which clear to its
/// diameter (#8407), and generates.
#[test]
fn rest_machining_holds_auto_to_the_ring_limit_at_every_stepover() {
    // The refusals: rest on, Auto over the ring limit.
    let (world, _h) = job("BB-0600-R1", pocket2d_rest(PocketStrategy::Auto, 3.5));
    let why = generated(&world)
        .unwrap_or_else(|| panic!("BB-0600-R1 Auto with rest at 3.5: the wide stepover was not refused - rest lays the rings of Waterline at every stepover and the 2 mm ring limit was passed"));
    assert!(why.contains("stepover 3.500 mm leaves bands the tool cannot reach (at most 2.000 mm for the Auto strategy"), "{why}");
    assert!(why.contains("rest machining lays the rings of Waterline at every stepover"), "{why}");
    holds_the_post(&world, "rest-auto-3.5");
    let (world, _h) = job("EM-0600-4FL", pocket2d_rest(PocketStrategy::Auto, 3.5));
    let why = generated(&world)
        .unwrap_or_else(|| panic!("EM-0600-4FL Auto with rest at 3.5: the wide stepover was not refused - rest lays the rings at every stepover and the 3 mm ring limit was passed"));
    assert!(why.contains("stepover 3.500 mm leaves bands the tool cannot reach (at most 3.000 mm for the Auto strategy"), "{why}");
    holds_the_post(&world, "rest-auto-em-3.5");
    // Within the ring limit the rest operation generates.
    for (tool, step) in [("BB-0600-R1", 2.0), ("EM-0600-4FL", 3.0)] {
        let (world, mut h) = job(tool, pocket2d_rest(PocketStrategy::Auto, step));
        h.execute(&world, GenerateOperation::new(&world, "O").expect("the ring limit generates with rest on"));
        let e = model::find_by_name(&world, "O").expect("op");
        assert!(model::toolpath_of(&world, &e).is_some(), "{tool} Auto with rest at {step}: a path is cached");
    }
    // Without rest the same stepover on the square end mill lays its rows
    // over half the diameter and generates: rest is what moves the law.
    let (world, mut h) = job("EM-0600-4FL", pocket2d(PocketStrategy::Auto, 3.5));
    h.execute(&world, GenerateOperation::new(&world, "O").expect("the rows of a square end mill generate over half its diameter"));
    let e = model::find_by_name(&world, "O").expect("op");
    assert!(model::toolpath_of(&world, &e).is_some(), "EM-0600-4FL Auto at 3.5 without rest: a path is cached");
}

/// The highest point (mm) the tip of radius `r` leaves on the floor, read
/// from the cutting moves of `tool`: a tool that lays the same passes at
/// the step it reads, and the reading is geometry - `out = d - (R - r)`,
/// the material that stays `r - sqrt(r^2 - out^2)`. `load` sets the
/// optimal load where the strategy steps by it. The issue's grid: the
/// tool-centre area of the plate at 0.25 mm.
fn leftover(tool: &str, how: PocketStrategy, step: f64, r: f64, load: Option<f64>) -> f64 {
    let mut params = pocket2d(how, step);
    if let (Some(load), OpParams::Pocket { optimal_load, .. }) = (load, &mut params) {
        *optimal_load = load;
    }
    let (world, mut h) = job(tool, params);
    h.execute(&world, GenerateOperation::new(&world, "O").expect("the tool lays these passes"));
    let e = model::find_by_name(&world, "O").expect("op");
    let path = model::toolpath_of(&world, &e).expect("a path");
    let on = |z: f64| (z - 10.0).abs() < 1e-6;
    let cuts: Vec<_> = path.path.moves.iter().filter(|m| on(m.from.z) && on(m.to.z)).map(|m| (m.from, m.to)).collect();
    assert!(!cuts.is_empty(), "the floor is cut");
    let mut worst = 0.0_f64;
    for i in 0..=136 {
        for j in 0..=96 {
            let (x, y) = (-17.0 + 0.25 * f64::from(i), -12.0 + 0.25 * f64::from(j));
            let d = cuts
                .iter()
                .map(|(a, b)| {
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let t = (((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
                    (x - a.x - t * dx).hypot(y - a.y - t * dy)
                })
                .fold(f64::INFINITY, f64::min);
            let out = (d - (3.0 - r)).max(0.0);
            let left = if out >= r {
                if out > r + 1e-6 {
                    4.0
                } else {
                    r
                }
            } else {
                r - (r * r - out * out).max(0.0).sqrt()
            };
            worst = worst.max(left);
        }
    }
    worst
}

/// The law's own geometry: at the limit nothing stands, and at the
/// diameter the issue's 0.859 mm does.
#[test]
fn the_pocket2d_limit_leaves_no_ridge_and_the_diameter_does() {
    // The rows: nothing stands at the 4 mm flat, the 6 mm diameter of the
    // issue leaves about a millimetre (its grid read 0.859).
    assert!(leftover("EM-0600-4FL", PocketStrategy::Zigzag, 4.0, 1.0, None) <= 1e-6, "{}", leftover("EM-0600-4FL", PocketStrategy::Zigzag, 4.0, 1.0, None));
    assert!(leftover("EM-0600-4FL", PocketStrategy::Zigzag, 6.0, 1.0, None) > 0.7, "{}", leftover("EM-0600-4FL", PocketStrategy::Zigzag, 6.0, 1.0, None));
    // The rounds: nothing stands at half the flat, the 3 mm of the issue
    // stands at least its corner radius (its reading: 3.000 mm from the
    // tool centre, at least 1 mm stays).
    assert!(leftover("EM-0600-4FL", PocketStrategy::Waterline, 2.0, 1.0, None) <= 1e-6, "{}", leftover("EM-0600-4FL", PocketStrategy::Waterline, 2.0, 1.0, None));
    assert!(leftover("EM-0600-4FL", PocketStrategy::Waterline, 3.0, 1.0, None) >= 1.0 - 1e-6, "{}", leftover("EM-0600-4FL", PocketStrategy::Waterline, 3.0, 1.0, None));
}