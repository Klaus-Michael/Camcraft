//! The 2D Offset's start and exit picks (#3325) through the application,
//! on the maintainer's shape of job (#1448): an Outside containment, the
//! tool cutting the stock round a part. A module of the
//! `start_exit_shared` suite.

use super::*;

const MILL: &str = "EM-0600-4FL";

/// A 10 mm square block (z 0..10) in a 40 x 40 box of stock, with a
/// 6 mm end mill.
fn block_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, shape, camcraft_app::schema::Location::default()).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;

/// Rings round the block, two levels, from the side that `side` gives.
fn offset(start: Pick, exit: Pick, side: camcraft_app::machining2d::PassStart) -> camcraft_app::schema::Operation {
    let pick = |(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y));
    let mut params = camcraft_app::operation::seed_params(OpType::Offset2D.ordinal());
    if let OpParams::Offset2D { pass_start, entry, stepdown, top_z, bottom_z, clearance_z, picks, .. } = &mut params {
        *pass_start = side;
        *entry = camcraft_app::machining3d::Entry3D::Plunge;
        *stepdown = 4.0;
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(2.0);
        *clearance_z = Height::fixed(25.0);
        *picks = camcraft_app::path_picks::PathPicks { start: start.map(pick).into_iter().collect(), exit: exit.map(pick).into_iter().collect(), tabs: Vec::new() };
    }
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src: camcraft_app::operation::SrcRef::Entity("block".into()),
        params,
        stamp: None,
        setup: None,
        area: camcraft_app::operation::AreaControls {
            containment: Some(camcraft_app::operation::Containment::Outside),
            ..Default::default()
        },
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

type Side = camcraft_app::machining2d::PassStart;

/// Every cut move, sampled each 0.25 mm, keeps the tool radius (3 mm,
/// less 0.01) off the block.
fn no_gouge(t: &camcraft_app::cl::Toolpath) {
    for m in t.moves.iter().filter(|m| m.kind != camcraft_app::cl::MoveKind::Rapid) {
        for (a, b) in m.chords(0.01) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let n = ((len / 0.25).ceil() as usize).max(1);
            for k in 0..=n {
                let f = k as f64 / n as f64;
                let (x, y) = (a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
                let (dx, dy) = ((x.abs() - 5.0).max(0.0), (y.abs() - 5.0).max(0.0));
                assert!(dx.hypot(dy) >= 2.99, "a cut gouges the block at ({x}, {y})");
            }
        }
    }
}

/// Where each level's first cut starts, and where its last cut ends.
fn level_ends(t: &camcraft_app::cl::Toolpath) -> Vec<(f64, Point2, Point2)> {
    let mut out: Vec<(f64, Point2, Point2)> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9) {
        let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        match out.iter_mut().find(|(z, _, _)| (z - m.from.z).abs() < 1e-6) {
            Some(level) => level.2 = to,
            None => out.push((m.from.z, from, to)),
        }
    }
    out
}

fn close(a: Point2, x: f64, y: f64) -> bool {
    (a.x - x).hypot(a.y - y) < 0.05
}

#[test]
fn offset_round_a_part_starts_and_leaves_at_the_picks() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    // Inside starts on the ring round the part (3 mm off its wall).
    let auto = generate(offset(None, None, Side::Inside)).expect("the automatic offset");
    let t = generate(offset(Some((8.0, 0.0)), None, Side::Inside)).expect("the picked start");
    let levels = level_ends(&t);
    assert_eq!(levels.len(), 2, "{levels:?}");
    // The plunge stands beside the ring and the next feed joins it at the
    // pick (the same entry shape as the motion suite's outside wall).
    for (z, _, _) in &levels {
        let k = t
            .moves
            .iter()
            .position(|m| m.kind == camcraft_app::cl::MoveKind::Plunge && (m.to.z - z).abs() < 1e-6)
            .expect("a plunge");
        let at = t.moves[k].to;
        let on = t.moves[k + 1].to;
        assert!(close(Point2::new(on.x, on.y), 8.0, 0.0), "Z {z}: the ring is joined at the pick: {on:?}");
        assert!((at.x - 8.0).hypot(at.y) < 6.0 * 1.5, "Z {z}: the plunge stands by the pick: {at:?}");
    }
    no_gouge(&t);
    // The exit, on the last ring of the automatic plan.
    let end = level_ends(&auto).last().map(|l| l.2).expect("a level");
    let want = (-end.x, -end.y);
    let t = generate(offset(None, Some(want), Side::Inside)).expect("the picked exit");
    let got = level_ends(&t).last().map(|l| l.2).expect("a level");
    assert!((got.x - want.0).hypot(got.y - want.1) < 6.0 * 1.5, "the cut leaves beside the exit: {got:?} for {want:?}");
    assert!(got != end, "the exit moved: {got:?}");
    no_gouge(&t);
    assert_eq!(generate(offset(None, None, Side::Inside)).expect("again"), auto, "no pick is the automatic path");
}

#[test]
fn offset_refuses_an_impossible_pick_by_name() {
    let world = block_world();
    let e = camcraft_app::operation::generate(&world, &offset(Some((60.0, 60.0)), None, Side::Inside), "")
        .err()
        .map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("start point (60.000, 60.000)") && m.contains("2D Offset")), "{e:?}");
}

#[test]
fn offset_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Offset", "tool": "EM-1000-4FL", "name": "Off" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Off", "params": { "picks": { "start": [[12.25, 5.75]], "exit": [[-7.75, 3.25]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the 2D Offset takes both picks: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    let text = held(&mut s);
    assert!(text.contains("12.25") && text.contains("-7.75"), "the job carries the picks: {text:.600}");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("12.25"), "undo restores the automatic entry");
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("12.25"), "redo states the picks again");
}
