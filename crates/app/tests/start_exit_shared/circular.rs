//! The Circular's start and exit picks (#3325) through the application: a
//! pick is a ray from the circle's centre; the first ring starts on the
//! start ray, the last ring runs on to the exit ray, and a pick that is not
//! a ray inside the circle is refused by name. A module of the
//! `start_exit_shared` suite.

use super::*;

const MILL: &str = "EM-0600-4FL";

/// Stock only (a 40 x 40 box), with a 6 mm end mill: the circle is typed.
fn world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, shape, camcraft_app::schema::Location::default()).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;
type Side = camcraft_app::machining2d::PassStart;

/// A flat Circular: radius 10 about (2, 3), Inside first, one level.
fn circular(start: Pick, exit: Pick, vault: bool) -> camcraft_app::schema::Operation {
    let pick = |(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y));
    let mut params = camcraft_app::operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular { center, radius, pass_start, entry, stepdown, stepover, top_z, bottom_z, clearance_z, climb, vault: v, picks, .. } = &mut params {
        *center = Point2::new(2.0, 3.0);
        *radius = 10.0;
        *pass_start = Side::Inside;
        *entry = camcraft_app::machining3d::Entry3D::Plunge;
        *stepover = 2.0;
        *stepdown = 8.0;
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(2.0);
        *clearance_z = Height::fixed(25.0);
        *climb = true;
        *v = vault;
        *picks = camcraft_app::path_picks::PathPicks { start: start.map(pick).into_iter().collect(), exit: exit.map(pick).into_iter().collect(), tabs: Vec::new() };
    }
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src: camcraft_app::operation::SrcRef::Entity("block".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// The polar angle of a point about the circle's centre, degrees.
fn angle(x: f64, y: f64) -> f64 {
    (y - 3.0).atan2(x - 2.0).to_degrees().rem_euclid(360.0)
}

fn near(a: f64, b: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) < 0.5
}

#[test]
fn circular_starts_and_leaves_on_the_picked_rays() {
    let world = world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    let auto = generate(circular(None, None, false)).expect("the automatic circular");
    // A start pick on the ray at 90 degrees; an exit pick on 200 degrees.
    let (sx, sy) = (2.0, 3.0 + 5.0);
    let (ex, ey) = (2.0 + 4.0 * 200f64.to_radians().cos(), 3.0 + 4.0 * 200f64.to_radians().sin());
    let t = generate(circular(Some((sx, sy)), Some((ex, ey)), false)).expect("the picked circular");
    let feeds: Vec<_> = t.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.arc.is_some()).collect();
    let first = feeds.first().expect("a ring");
    assert!(near(angle(first.from.x, first.from.y), 90.0), "the first ring starts at {}", angle(first.from.x, first.from.y));
    let last = feeds.last().expect("a ring");
    assert!(near(angle(last.to.x, last.to.y), 200.0), "the last ring ends at {}", angle(last.to.x, last.to.y));
    // The tool centre never leaves the circle of radius 10 - 3.
    for m in feeds {
        for q in [m.from, m.to] {
            assert!((q.x - 2.0).hypot(q.y - 3.0) <= 7.0 + 1e-6, "a cut leaves the disk: {q:?}");
        }
    }
    assert_eq!(generate(circular(None, None, false)).expect("again"), auto, "no pick is the automatic path");
}

#[test]
fn circular_refuses_an_unfit_pick_by_name() {
    let world = world();
    let refused = |op| camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
    let centre = refused(circular(Some((2.0, 3.0)), None, false));
    assert!(centre.as_deref().is_some_and(|m| m.contains("start point") && m.contains("centre")), "{centre:?}");
    let outside = refused(circular(None, Some((30.0, 3.0)), false));
    assert!(outside.as_deref().is_some_and(|m| m.contains("exit point") && m.contains("outside the circle")), "{outside:?}");
    let vault = refused(circular(Some((5.0, 3.0)), None, true));
    assert!(vault.as_deref().is_some_and(|m| m.contains("vault Circular")), "{vault:?}");
}

#[test]
fn circular_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "Circular", "tool": "EM-1000-4FL", "name": "Cir" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Cir", "params": { "picks": { "start": [[12.25, 5.75]], "exit": [[-7.75, 3.25]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the Circular takes both picks: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    let text = held(&mut s);
    assert!(text.contains("12.25") && text.contains("-7.75"), "the job carries the picks: {text:.600}");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("12.25"), "undo restores the automatic entry");
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("12.25"), "redo states the picks again");
}
