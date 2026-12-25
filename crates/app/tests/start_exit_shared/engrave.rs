//! The Engrave's start and exit picks (#3325) through the application:
//! the engraved loop nearest the start pick is cut first from where the
//! pick meets it, the loop nearest the exit pick is cut last and stops
//! where the pick meets it, a pick the engrave cannot hold (reach,
//! same-loop, tilted, sketch, or "Do not touch") is refused by name, and
//! an Engrave without a pick is the earlier Engrave to the move. A
//! module of the `start_exit_shared` suite.
//!
//! Provenance: our own fixture (a 40 x 40 brick and two-loop plate); no
//! vendor material.
//! Gate map (#3325): covers app::operation (generate: the Engrave arm;
//! pick_kinds), app::commands (EditOperationParams), app::mcp (tools
//! schema, edit_operation), motion::machining2d (trace_picks).

use super::*;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, SrcRef};
use camcraft_app::path_picks::{PathPick, PathPicks};

/// A 6 mm end mill: a pick may sit 9 mm (1.5 diameters) from the line.
const MILL: &str = "EM-0600-4FL";

fn brick_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "plate",
            cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0)),
        ),
    );
    let stock = SetStock::new(
        &world,
        camcraft_app::stock::StockShape::FromModel { source: "plate".into() },
        Default::default(),
    );
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == MILL)
        .map(|(_, t)| t)
        .expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;

fn engrave_params(start: Pick, exit: Pick) -> OpParams {
    let pick = |(x, y)| PathPick::xy(Point2::new(x, y));
    OpParams::Engrave {
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(9.5),
        stepdown: 0.25,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: PathPicks {
            start: start.map(pick).into_iter().collect(),
            exit: exit.map(pick).into_iter().collect(), tabs: Vec::new(),
        }
        .into(),
    }
}

fn engrave_op(src: SrcRef, start: Pick, exit: Pick) -> camcraft_app::schema::Operation {
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src,
        params: engrave_params(start, exit),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

fn generated(world: &flecs_ecs::prelude::World, start: Pick, exit: Pick) -> Result<Toolpath, String> {
    camcraft_app::operation::generate(world, &engrave_op(SrcRef::Entity("plate".into()), start, exit), "")
        .map(|(t, _)| t)
        .map_err(|e| format!("{e:?}"))
}

fn entry_and_exit(path: &Toolpath) -> ((f64, f64), (f64, f64)) {
    let first = path.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a first descent");
    let last = path.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a last feed");
    ((first.to.x, first.to.y), (last.to.x, last.to.y))
}

fn at(p: (f64, f64), q: (f64, f64)) -> bool {
    (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9
}

fn automatic(world: &flecs_ecs::prelude::World) -> (Toolpath, (f64, f64), (f64, f64)) {
    let auto = generated(world, None, None).expect("the automatic engrave");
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
fn the_engrave_takes_a_start_and_an_exit_pick() {
    let cap = KindInfo::ALL
        .iter()
        .find(|k| k.ty == OpType::Engrave)
        .map(KindInfo::pick)
        .expect("the Engrave");
    assert_eq!(cap, PickCapability::Chain, "an engrave pick is a point on one of its loops");
    assert!(cap.takes(PickRole::Start) && cap.takes(PickRole::Exit));
}

#[test]
fn engrave_without_a_pick_is_the_earlier_engrave() {
    let world = brick_world();
    let (auto, e0, _) = automatic(&world);
    assert_eq!(generated(&world, None, None).expect("again"), auto, "no pick is the automatic engrave, move for move");
    let same = generated(&world, Some(e0), None).expect("a pick on the automatic start");
    assert_eq!(same.moves, auto.moves, "a pick at the automatic start is the earlier engrave");
}

#[test]
fn engrave_starts_at_the_start_pick_and_stops_at_the_exit_pick() {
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

    let got = generated(&world, Some(far), Some(far)).expect("a start and an exit at one place");
    let (entry, exit) = entry_and_exit(&got);
    assert!(at(entry, far) && at(exit, far), "{entry:?} .. {exit:?}");
}

#[test]
fn engrave_reorders_several_loops_by_start_and_exit_picks() {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let mut facets = cube(Point3::new(-30.0, -10.0, 0.0), Point3::new(-10.0, 10.0, 10.0))
        .facets
        .to_vec();
    facets.extend_from_slice(
        &cube(Point3::new(10.0, -5.0, 0.0), Point3::new(20.0, 5.0, 10.0)).facets,
    );
    h.execute(&world, ImportModel::from_mesh("twin", Mesh::from_facets(facets)));
    let stock = SetStock::new(
        &world,
        camcraft_app::stock::StockShape::Box { dx: 80.0, dy: 40.0, dz: 10.0 },
        Default::default(),
    );
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == MILL)
        .map(|(_, t)| t)
        .expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));

    // Auto starts on the larger left loop (-30..-10); pick small right loop for start, large left loop for exit.
    let op = engrave_op(SrcRef::Entity("twin".into()), Some((20.0, 0.0)), Some((-30.0, 0.0)));
    let (path, _) = camcraft_app::operation::generate(&world, &op, "").expect("two-loop engrave");
    let (entry, exit) = entry_and_exit(&path);
    assert!(at(entry, (20.0, 0.0)), "starts on the smaller picked loop: {entry:?}");
    assert!(at(exit, (-30.0, 0.0)), "ends on the larger exit loop: {exit:?}");
}

#[test]
fn engrave_refuses_impossible_sketch_tilt_and_avoid_picks_by_name() {
    use camcraft_app::commands::{CreateOperation, DxfOptions, EditOperationParams, History, ImportDxf, ImportModel};
    let world = brick_world();
    let (_, e0, far) = automatic(&world);
    let why = generated(&world, Some(far), Some(e0)).expect_err("two places of one loop");
    assert!(
        why.contains("exit point") && (why.contains("the traced loop is closed") || why.contains("cannot also be cut last")),
        "{why}"
    );
    let why = generated(&world, Some((far.0 + 500.0, far.1)), None).expect_err("a start pick 500 mm off the line");
    assert!(why.contains("start point") && why.contains("farther than the 9.000 mm"), "{why}");

    // Tilted (3+2) Engrave refuses at the command door.
    let mut h = History::default();
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "E1", MILL, src, engrave_params(None, None)).expect("create"));
    let mut tilted = engrave_params(Some((20.0, 0.0)), None);
    if let OpParams::Engrave { tilt, .. } = &mut tilted {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0, 0.0, 0.0] });
    }
    match EditOperationParams::new(&world, "E1", tilted) {
        Ok(_) => panic!("a tilted engrave with a pick is refused"),
        Err(e) => assert!(e.to_string().contains("start point") && e.to_string().contains("tilted (3+2) engrave"), "{e}"),
    }
    assert!(EditOperationParams::new(&world, "E1", engrave_params(Some((20.0, 0.0)), None)).is_ok(), "an untilted engrave takes the pick");

    // "Do not touch" with a pick is refused by name.
    h.execute(
        &world,
        ImportModel::from_mesh(
            "guard",
            cube(Point3::new(30.0, -5.0, 0.0), Point3::new(36.0, 5.0, 10.0)),
        ),
    );
    let guard_entity = model::find_by_name(&world, "guard").expect("guard entity");
    let guard_face = model::features_of(&world, &guard_entity)
        .expect("guard features")
        .faces
        .first()
        .expect("guard face")
        .id;
    let mut avoid_op = engrave_op(SrcRef::Entity("plate".into()), Some((20.0, 0.0)), None);
    avoid_op.area.do_not_touch = DoNotTouch {
        clearance: 0.0,
        picks: vec![GeoSel { entity: "guard".into(), feature: FeatureSel::Face(guard_face) }],
    };
    let err = camcraft_app::operation::generate(&world, &avoid_op, "")
        .map_err(|e| format!("{e:?}"))
        .expect_err("Engrave with Do not touch and picks is refused");
    assert!(err.contains("Engrave") && err.contains("Do not touch"), "{err}");

    // Sketch strokes with a pick are refused by name.
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nmark\n10\n0\n20\n0\n11\n10\n21\n0\n0\nENDSEC\n0\nEOF\n";
    h.execute(
        &world,
        ImportDxf::from_bytes(&world, None, "mark.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"),
    );
    let sketch_op = engrave_op(
        SrcRef::Selection(vec![GeoSel {
            entity: "mark".into(),
            feature: FeatureSel::SketchLayer("mark".into()),
        }]),
        Some((5.0, 0.0)),
        None,
    );
    let err = camcraft_app::operation::generate(&world, &sketch_op, "")
        .map_err(|e| format!("{e:?}"))
        .expect_err("Engrave on sketch strokes with picks is refused");
    assert!(err.contains("Engrave") && err.contains("sketch pick"), "{err}");
}

#[test]
fn engrave_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "Engrave", "tool": "EM-1000-4FL", "name": "EN" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "EN", "params": { "picks": { "start": [[17.25, 3.0]], "exit": [[17.25, 3.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the Engrave takes both picks: {r}");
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
    assert!(doc.contains("Engrave (its chains are closed loops"), "the schema names the Engrave and its limits: {doc}");
}
