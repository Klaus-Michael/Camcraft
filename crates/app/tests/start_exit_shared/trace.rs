//! The Trace's start and exit picks (#3325) through the application: the
//! traced loop nearest the start pick is cut first from where the pick
//! meets it, the loop nearest the exit pick is cut last and stops where
//! the pick meets it, a pick the trace cannot hold is refused by name,
//! and a Trace without a pick is the earlier Trace to the move. A module
//! of the `start_exit_shared` suite.
//!
//! Provenance: our own fixture (a 40 x 40 brick); no vendor material.
//! Gate map (#3325): covers app::operation (generate: the Trace arm;
//! pick_kinds), app::commands (EditOperationParams), app::mcp (tools
//! schema, edit_operation), motion::machining2d (trace_picks).

use super::*;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::path_picks::{PathPick, PathPicks};

/// A 6 mm end mill: a pick may sit 9 mm (1.5 diameters) from the line.
const MILL: &str = "EM-0600-4FL";

/// A 40 x 40 brick, z 0..10, as its own stock, with the end mill.
fn brick_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::FromModel { source: "plate".into() }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;

/// A mark 0.5 mm deep on the brick's top, in two levels.
fn trace_params(start: Pick, exit: Pick) -> OpParams {
    let pick = |(x, y)| PathPick::xy(Point2::new(x, y));
    OpParams::Trace {
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(9.5),
        stepdown: 0.25,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: PathPicks { start: start.map(pick).into_iter().collect(), exit: exit.map(pick).into_iter().collect(), tabs: Vec::new() }.into(),
        edge: None,
    }
}

fn trace_op(start: Pick, exit: Pick) -> camcraft_app::schema::Operation {
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src: camcraft_app::operation::SrcRef::Entity("plate".into()),
        params: trace_params(start, exit),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false, spindle_rpm: None,
    }
}

fn generated(world: &flecs_ecs::prelude::World, start: Pick, exit: Pick) -> Result<Toolpath, String> {
    camcraft_app::operation::generate(world, &trace_op(start, exit), "").map(|(t, _)| t).map_err(|e| format!("{e:?}"))
}

/// Where the cutter first goes down and where its last feed stops (XY).
fn entry_and_exit(path: &Toolpath) -> ((f64, f64), (f64, f64)) {
    let first = path.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a first descent");
    let last = path.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a last feed");
    ((first.to.x, first.to.y), (last.to.x, last.to.y))
}

fn at(p: (f64, f64), q: (f64, f64)) -> bool {
    (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9
}

/// The automatic trace of the brick, where it starts, and the point of
/// its line farthest from that start (a point of the same closed loop).
fn automatic(world: &flecs_ecs::prelude::World) -> (Toolpath, (f64, f64), (f64, f64)) {
    let auto = generated(world, None, None).expect("the automatic trace");
    let (e0, x0) = entry_and_exit(&auto);
    assert!(at(e0, x0), "a closed loop stops where it starts: {e0:?} .. {x0:?}");
    let far = auto
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| (m.to.x, m.to.y))
        .max_by(|a, b| (a.0 - e0.0).hypot(a.1 - e0.1).total_cmp(&(b.0 - e0.0).hypot(b.1 - e0.1)))
        .expect("a feed");
    assert!((far.0 - e0.0).hypot(far.1 - e0.1) > 1.0, "the loop has a point away from its start: {far:?}");
    (auto, e0, far)
}

#[test]
fn the_trace_takes_a_start_and_an_exit_pick() {
    let cap = KindInfo::ALL.iter().find(|k| k.ty == OpType::Trace).map(KindInfo::pick).expect("the Trace");
    assert_eq!(cap, PickCapability::Chain, "a trace pick is a point on one of its loops");
    assert!(cap.takes(PickRole::Start) && cap.takes(PickRole::Exit));
}

#[test]
fn trace_without_a_pick_is_the_earlier_trace() {
    let world = brick_world();
    let (auto, e0, _) = automatic(&world);
    assert_eq!(generated(&world, None, None).expect("again"), auto, "no pick is the automatic trace, move for move");
    // A pick on the automatic start changes no move.
    let same = generated(&world, Some(e0), None).expect("a pick on the automatic start");
    assert_eq!(same.moves, auto.moves, "a pick at the automatic start is the earlier trace");
}

#[test]
fn trace_starts_at_the_start_pick_and_stops_at_the_exit_pick() {
    let world = brick_world();
    let (auto, e0, far) = automatic(&world);
    let got = generated(&world, Some(far), None).expect("a start pick on the line");
    let (entry, exit) = entry_and_exit(&got);
    assert!(at(entry, far), "the cutter goes down at the start pick: {entry:?} / {far:?}");
    assert!(at(exit, far), "the closed loop stops there too: {exit:?}");
    assert!(!at(entry, e0), "the start moved off the automatic one");
    assert_eq!(got.moves.len(), auto.moves.len(), "a pick on a point of the line adds no move");

    let got = generated(&world, None, Some(far)).expect("an exit pick on the line");
    let (_, exit) = entry_and_exit(&got);
    assert!(at(exit, far), "the last feed stops at the exit pick: {exit:?} / {far:?}");

    // Both picks at one place hold.
    let got = generated(&world, Some(far), Some(far)).expect("a start and an exit at one place");
    let (entry, exit) = entry_and_exit(&got);
    assert!(at(entry, far) && at(exit, far), "{entry:?} .. {exit:?}");
}

#[test]
fn trace_refuses_an_impossible_pick_by_name() {
    let world = brick_world();
    let (_, e0, far) = automatic(&world);
    // A start and an exit at two places of one closed loop.
    let why = generated(&world, Some(far), Some(e0)).expect_err("two places of one loop");
    assert!(why.contains("exit point") && (why.contains("the traced loop is closed") || why.contains("cannot also be cut last")), "{why}");
    // A pick far from the line is not moved to it.
    let why = generated(&world, Some((far.0 + 500.0, far.1)), None).expect_err("a start pick 500 mm off the line");
    assert!(why.contains("start point") && why.contains("farther than the 9.000 mm"), "{why}");
    let why = generated(&world, None, Some((far.0, far.1 - 500.0))).expect_err("an exit pick 500 mm off the line");
    assert!(why.contains("exit point") && why.contains("farther than"), "{why}");
}

#[test]
fn a_tilted_trace_refuses_a_pick_at_the_door() {
    use camcraft_app::commands::{CreateOperation, EditOperationParams, History};
    let world = brick_world();
    let mut h = History::default();
    let src = camcraft_app::operation::SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "T1", MILL, src, trace_params(None, None)).expect("create"));
    let mut tilted = trace_params(Some((20.0, 0.0)), None);
    if let OpParams::Trace { tilt, .. } = &mut tilted {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0, 0.0, 0.0] });
    }
    match EditOperationParams::new(&world, "T1", tilted) {
        Ok(_) => panic!("a tilted trace with a pick is refused"),
        Err(e) => assert!(e.to_string().contains("start point") && e.to_string().contains("tilted (3+2) trace"), "{e}"),
    }
    // The same pick without the tilt is taken.
    assert!(EditOperationParams::new(&world, "T1", trace_params(Some((20.0, 0.0)), None)).is_ok(), "an untilted trace takes the pick");
}

#[test]
fn trace_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "Trace", "tool": "EM-1000-4FL", "name": "TR" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "TR", "params": { "picks": { "start": [[17.25, 3.0]], "exit": [[17.25, 3.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the Trace takes both picks: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    let job_text = held(&mut s);
    assert!(job_text.contains("17.25"), "the job carries the picks: {job_text:.600}");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("17.25"), "undo restores the automatic start");
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("17.25"), "redo states the picks again");
    let reply = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })).expect("an answer");
    let doc = reply["result"]["tools"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "edit_operation"))
        .map(|t| t["inputSchema"]["properties"]["params"]["description"].as_str().unwrap_or_default().to_owned())
        .unwrap_or_default();
    assert!(doc.contains("Trace (its chains are closed loops"), "the schema names the Trace and its limits: {doc}");
}
