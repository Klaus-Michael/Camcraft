//! The 2D Adaptive's start pick (#3327) through the application: the
//! entry of each level stands at the pick, and a pick that the plan
//! cannot hold is refused by name. A module of the `start_exit_shared`
//! suite. The exit pick is the next slice of #3327.

use super::*;

const MILL: &str = "EM-0600-4FL";

/// A 6 x 6 mm post (z 0..10) in a 40 x 40 box of stock, a 6 mm end mill: the Adaptive
/// clears the stock round the post (a square pocket with an island).
fn block_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 10.0))));
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, shape, camcraft_app::schema::Location::default()).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

/// A helical 2D Adaptive over the block's footprint, one level.
fn adaptive(start: Option<(f64, f64)>, exit: Option<(f64, f64)>) -> camcraft_app::schema::Operation {
    let pick = |(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y));
    let mut params = camcraft_app::operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { entry, helix_radius, optimal_load, stepdown, top_z, bottom_z, clearance_z, picks, .. } = &mut params {
        *entry = camcraft_app::machining3d::Entry3D::Helix;
        *helix_radius = 1.5;
        *optimal_load = 0.4;
        *stepdown = 8.0;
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
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// Where the first descent of the path begins (the helix's west end).
fn first_descent(t: &camcraft_app::cl::Toolpath) -> Point2 {
    let m = t.moves.iter().find(|m| m.to.z < m.from.z - 1e-9 && m.to.z < 10.0 - 1e-6).expect("a descent");
    Point2::new(m.from.x, m.from.y)
}

#[test]
fn the_start_pick_is_where_the_helix_goes_down() {
    // The baseline run read no pick: the planner seeded its own helix.
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    let auto = generate(adaptive(None, None)).expect("the automatic adaptive");
    let t = generate(adaptive(Some((12.0, 12.0)), None)).expect("the picked start");
    // The helix of radius 1.5 goes down one radius from its centre, the pick.
    let at = first_descent(&t);
    assert!(((at.x - 12.0).hypot(at.y - 12.0) - 1.5).abs() < 0.05, "the helix is centred on the pick: {at:?}");
    let was = first_descent(&auto);
    assert!((was.x - 12.0).hypot(was.y - 12.0) > 3.0, "the planner's own entry is elsewhere: {was:?}");
    assert_eq!(generate(adaptive(None, None)).expect("again"), auto, "no pick is the automatic path");
}

#[test]
fn a_start_pick_outside_the_region_is_refused_by_name() {
    let world = block_world();
    let e = camcraft_app::operation::generate(&world, &adaptive(Some((60.0, 60.0)), None), "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("start point (60.000, 60.000)") && m.contains("2D Adaptive")), "{e:?}");
}

#[test]
fn a_setting_that_cannot_seat_the_start_pick_refuses_it_by_name() {
    let world = block_world();
    let refused = |op| camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}")).unwrap_or_default();
    let mut ramp = adaptive(Some((8.0, 3.0)), None);
    if let OpParams::Adaptive2D { entry, .. } = &mut ramp.params {
        *entry = camcraft_app::machining3d::Entry3D::Ramp;
    }
    let m = refused(ramp);
    assert!(m.contains("start point (8.000, 3.000)") && m.contains("Helix and Plunge"), "{m}");
    let mut troch = adaptive(Some((8.0, 3.0)), None);
    if let OpParams::Adaptive2D { method, .. } = &mut troch.params {
        *method = camcraft_app::machining2d::AdaptiveMethod::Trochoidal;
    }
    let m = refused(troch);
    assert!(m.contains("start point (8.000, 3.000)") && m.contains("Spiral"), "{m}");
    let mut inside = adaptive(Some((8.0, 3.0)), None);
    if let OpParams::Adaptive2D { pass_start, .. } = &mut inside.params {
        *pass_start = camcraft_app::machining2d::PassStart::Inside;
    }
    let m = refused(inside);
    assert!(m.contains("Pass starts at Auto"), "{m}");
}

#[test]
fn adaptive_takes_the_start_pick_at_the_door_and_refuses_the_exit_by_name() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Adaptive", "tool": "EM-1000-4FL", "name": "Ad" }));
    assert!(!err, "{r}");
    let (err, r) = call(&mut s, "edit_operation", json!({ "name": "Ad", "params": { "picks": { "start": [[12.25, 5.75]] } } }));
    assert!(!err, "the 2D Adaptive takes a start pick: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    assert!(held(&mut s).contains("12.25"), "the job carries the pick");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("12.25"), "undo restores the automatic entry");
    let (err, r) = call(&mut s, "edit_operation", json!({ "name": "Ad", "params": { "picks": { "exit": [[1.0, 2.0]] } } }));
    let text = r.to_string();
    assert!(err && text.contains("2D Adaptive") && text.contains("exit point is not taken") && text.contains("#3327"), "{text}");
    let (err, r) = call(&mut s, "list_operation_types", json!({}));
    assert!(!err);
    assert!(r.to_string().contains("start_exit"), "the kind list states its picks");
}
