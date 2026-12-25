//! #3573: a hole operation with a reamer or a counterbore. On Auto a
//! reamer reams (feed in, feed out) and a counterbore cuts one plunge to
//! its depth with the stated dwell, never a peck. Each generates, passes
//! the verifier and simulates on a plate. A counterbore that is wider
//! than the hole needs a stated depth. A piloted counterbore cuts in
//! `piloted_counterbore` (#4990).
//!
//! The tools are stated as JSON, the words a library file holds.
//!
//! Gate map (#3573): covers camcraft_app::operation (generate, tool_law),
//! camcraft_motion::drilling (cycle, hole), camcraft_app::stock_sim.
//!
//! Provenance: our own fixtures (common::solid_part); reaming and
//! counterboring practice of machining handbooks, RS-274/NGC G85 and G82.
//! No vendor material.
//!
//! A submodule of the `drill_prior` suite (#3187).

use crate::common::solid_part::{circle, plate, rect};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::cl::{CycleKind, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const REAMER: &str = "RM-0600";
const COUNTERBORE: &str = "CB-1100";
const PILOTED: &str = "CB-1100-P";

fn tool(base: &str, patch: Value) -> camcraft_app::tools::Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == base).map(|(_, t)| t).expect("catalog");
    let mut d = project::tool_to_json(&t);
    if let (Value::Object(o), Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    project::tool_from_json(&d).expect("the hole kind reads from its file words")
}

/// A 40 x 40 plate, z 0..10, with one hole of `radius` at the origin
/// from `floor` up (0 = through), in a stock of the same size, with the
/// three hole tools.
fn world(radius: f64, floor: f64) -> (World, History) {
    let mut f = Vec::new();
    plate(&rect(-20.0, -20.0, 20.0, 20.0), Some((&circle((0.0, 0.0), radius, 48), floor)), 0.0, 10.0, &mut f);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Default::default()).expect("stock"),
    );
    let tools = [
        (REAMER, tool("DR-0600", json!({ "kind": "reamer", "tip_angle": 0.0, "tip_diameter": 0.0, "flutes": 6 }))),
        (COUNTERBORE, tool("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0 }))),
        (
            PILOTED,
            tool("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.0, "width": 3.0 })),
        ),
    ];
    for (name, t) in tools {
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    (world, h)
}

fn drill(hole: Hole, bottom_z: Option<Height>, dwell: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

fn hole(radius: f64, floor_z: f64) -> Hole {
    Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: 10.0, floor_z, through: floor_z == 0.0, stepped: false }
}

fn generate(world: &World, h: &mut History, tool: &str, p: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, "OP", tool, SrcRef::Entity("plate".into()), p).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, "OP").map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, "OP").expect("op");
    assert_eq!(camcraft_app::operation::status_of(world, &e), OpStatus::Ok, "{tool}: generated and verified");
    Ok(model::toolpath_of(world, &e).expect("cached path").path)
}

#[test]
fn a_square_front_reamer_reams_a_drilled_hole_on_auto_and_simulates() {
    let (world, mut h) = world(3.0, 0.0);
    let t = generate(&world, &mut h, REAMER, drill(hole(3.0, 0.0), None, 0.0)).expect("a reamer reams");
    assert_eq!(t.cycles.len(), 1);
    let c = t.cycles[0];
    assert_eq!(c.kind, CycleKind::Ream, "Auto with a reamer is the reaming cycle");
    let g = &t.moves[c.first_move..];
    assert_eq!((g[0].kind, g[0].feed), (MoveKind::Plunge, Some(100.0)), "feed in");
    assert_eq!((g[1].kind, g[1].feed), (MoveKind::Feed, Some(100.0)), "feed out at the same feed");
    camcraft_app::stock_sim::simulate_document(&world).expect("the reaming program simulates");
    camcraft_app::stock_play::PlaySeed::gather(&world, false, 4096.0).expect("square front playback");
}

#[test]
fn a_reamer_wider_than_the_hole_is_refused_by_name() {
    let (world, mut h) = world(2.5, 0.0);
    let err = generate(&world, &mut h, REAMER, drill(hole(2.5, 0.0), None, 0.0)).expect_err("refused");
    assert!(err.contains("will not enter"), "{err}");
}

#[test]
fn a_counterbore_cuts_one_plunge_to_its_depth_with_the_dwell_and_simulates() {
    // An 11 mm recess, 4 mm deep: the counterbore's own shape.
    let (world, mut h) = world(5.5, 6.0);
    let t = generate(&world, &mut h, COUNTERBORE, drill(hole(5.5, 6.0), None, 0.5)).expect("a counterbore cuts");
    assert_eq!(t.cycles.len(), 1);
    let c = t.cycles[0];
    assert_eq!(c.kind, CycleKind::Drill, "one plunge, never a peck");
    assert_eq!((c.bottom_z, c.dwell), (6.0, 0.5), "the stated depth and the dwell at the bottom");
    let sim = camcraft_app::stock_sim::simulate_document(&world).expect("the counterbore program simulates");
    let floor = sim
        .surface
        .verts
        .iter()
        .filter(|v| (v.x * v.x + v.y * v.y).sqrt() < 4.0)
        .map(|v| v.z)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((floor - 6.0).abs() < 0.2, "the simulated recess floor is at the counterbore depth: {floor}");
}

#[test]
fn a_deep_counterbore_does_not_peck_on_auto() {
    // 9 mm deep with an 11 mm cutter is under one diameter; a 6 mm drill
    // at that depth pecks. Make it deeper than the diameter by a narrow
    // counterbore: 4 mm across, 9 mm deep.
    let (world, mut h) = world(2.0, 1.0);
    let narrow = tool("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 4.0 }));
    h.execute(&world, AddTool::new(&world, "CB-0400", narrow).expect("tool"));
    let t = generate(&world, &mut h, "CB-0400", drill(hole(2.0, 1.0), None, 0.0)).expect("a counterbore cuts");
    assert_eq!(t.cycles[0].kind, CycleKind::Drill);
}

#[test]
fn a_counterbore_wider_than_the_hole_needs_a_stated_depth() {
    // A 6 mm through hole: without a depth the 11 mm cutter would follow
    // the narrow hole to its floor.
    let (world, mut h) = world(3.0, 0.0);
    let err = generate(&world, &mut h, COUNTERBORE, drill(hole(3.0, 0.0), None, 0.0)).expect_err("refused");
    assert!(err.contains("counterbore") && err.contains("depth"), "{err}");
}

#[test]
fn a_changed_lead_or_pilot_makes_the_cached_path_stale() {
    use camcraft_app::commands::ChangeTool;
    let status = |world: &World| camcraft_app::operation::status_of(world, &model::find_by_name(world, "OP").expect("op"));
    // Change the square-front reamer to a lead chamfer with a 5.0 mm front.
    let (world, mut h) = world(3.0, 0.0);
    generate(&world, &mut h, REAMER, drill(hole(3.0, 0.0), None, 0.0)).expect("a reamer reams");
    let narrower = tool("DR-0600", json!({ "kind": "reamer", "tip_angle": 90.0, "tip_diameter": 5.0, "flutes": 6 }));
    h.execute(&world, ChangeTool::new(&world, REAMER, narrower).expect("change the lead"));
    assert_eq!(status(&world), OpStatus::Stale, "a reamer's lead chamfer is in the stamp");
    // A pilot on the counterbore decides if the cycle can run.
    let (recess, mut h) = self::world(5.5, 6.0);
    generate(&recess, &mut h, COUNTERBORE, drill(hole(5.5, 6.0), None, 0.0)).expect("a counterbore cuts");
    let piloted = tool("EM-1000-4FL", json!({ "kind": "counterbore", "diameter": 11.0, "tip_diameter": 6.0, "width": 3.0 }));
    h.execute(&recess, ChangeTool::new(&recess, COUNTERBORE, piloted).expect("add a pilot"));
    assert_eq!(status(&recess), OpStatus::Stale, "a counterbore's pilot is in the stamp");
}

#[test]
fn a_chamfered_reamer_is_refused_by_document_simulation_and_playback() {
    let (world, mut h) = world(3.0, 0.0);
    let name = "RM-0600-LEAD";
    h.execute(
        &world,
        AddTool::new(&world, name, tool(REAMER, json!({ "tip_angle": 90.0, "tip_diameter": 5.4 })))
            .expect("a sane chamfered reamer"),
    );
    generate(&world, &mut h, name, drill(hole(3.0, 0.0), None, 0.0)).expect("the reaming cycle generates");
    let verdict = camcraft_app::stock_sim::simulate_document(&world)
        .expect_err("a cylinder would remove material below the lead chamfer");
    let playback = camcraft_app::stock_play::PlaySeed::gather(&world, false, 4096.0)
        .expect_err("playback must not remove the chamfer's remaining stock");
    for why in [verdict, playback] {
        assert!(why.contains("OP") && why.contains(name) && why.contains("lead chamfer"), "{why}");
    }
}
