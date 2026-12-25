//! #5591: the 3D Finish boundary pass. On a 20 x 20 x 10 mm block the
//! Parallel raster with the pass on cuts one pass around the raster's
//! frame first, at the stated boundary feed, then the lines at the
//! operation's feed; the pass links into the first line without a
//! retract, and the first line stays within one stepover of the pass, so
//! it engages only its stepover. Off, the path and the stamp are those of
//! every earlier file, whatever feed is saved. Another pattern and a feed
//! that is not a positive number are refused by name. A flat end mill
//! takes the shaped Waterline arm, which does not read the pass: it
//! refuses the pass by name and never cuts without it. A raster direction
//! turned off the block's sides is refused by name, because the pass
//! would not cover the edge of the cut region. A 'Do not touch' tower on
//! the raster's edge makes the area clip cut the pass and the lines: the
//! edge that the clip makes is not covered by what is left of the pass, so
//! the operation is refused by name. With the tower clear of the plate the
//! clip cuts nothing, and the pass runs all four sides.
//!
//! Gate map: covers app::operation (generate's Finish3D arm, finish3d_shaped,
//! finish_clip, params digest, sane), app::project (params, params_impl), app::mcp (edit_operation),
//! camcraft_motion::finishing3d (boundary_pass, raster), camcraft_sim::verify.
//! Provenance: our own regression of the maintainer's request; analytic
//! block and tower fixtures; no vendor material consulted.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use camcraft_app::{model, project, tools, world};
use super::do_not_touch_support::setup_plate_and_tower;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const TOOL: &str = "BN-0600";
const TOP: f64 = 10.0;
const STEP: f64 = 2.0;
const OP_FEED: f64 = 800.0;
const PASS_FEED: f64 = 250.0;

fn document() -> (World, History) {
    document_with(TOOL)
}

fn document_with(tool_name: &str) -> (World, History) {
    let world = world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, TOP));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = StockShape::Box { dx: 28.0, dy: 28.0, dz: 12.0 };
    let loc = Location { pos: Point3::new(10.0, 10.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, loc).unwrap());
    let tool = tools::catalog().into_iter().find(|(name, _)| *name == tool_name).unwrap().1;
    h.execute(&world, AddTool::new(&world, tool_name, tool).unwrap());
    (world, h)
}

fn params(pattern: FinishPattern, on: bool, pass_feed: Option<f64>) -> OpParams {
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D {
        pattern: pat,
        tolerance,
        stepover,
        clearance_z,
        top_z,
        bottom_z,
        feed,
        boundary_pass,
        boundary_feed,
        ..
    } = &mut p
    else {
        panic!("expected the 3D Finish seed");
    };
    (*pat, *tolerance, *stepover, *feed) = (pattern, 0.05, Some(STEP), OP_FEED);
    (*boundary_pass, *boundary_feed) = (on, pass_feed);
    *clearance_z = Height::fixed(18.0);
    *top_z = Height::fixed(TOP);
    *bottom_z = Height::fixed(0.0);
    p
}

fn operation_with(world: &World, h: &mut History, p: OpParams) -> Operation {
    h.execute(world, CreateOperation::new(world, "Finish", TOOL, SrcRef::Entity("part".into()), p).unwrap());
    let entity = model::find_by_name(world, "Finish").unwrap();
    model::operation_of(world, &entity).unwrap()
}

fn stamp(world: &World, op: &Operation) -> operation::GenStamp {
    operation::current_stamp(world, TOOL, &op.src, &op.params, "Finish", op.setup.as_deref()).unwrap()
}

fn cuts_at(m: &Move, f: f64) -> bool {
    m.kind == MoveKind::Feed && m.feed.is_some_and(|v| (v - f).abs() < 1e-9)
}

/// The index range of the boundary pass's cutting moves, and the index of
/// the raster's first cutting move after it.
fn split(t: &Toolpath) -> (usize, usize, usize) {
    let first = t.moves.iter().position(|m| cuts_at(m, PASS_FEED)).expect("a boundary pass move");
    let last = t.moves.iter().rposition(|m| cuts_at(m, PASS_FEED)).expect("a boundary pass move");
    let raster = (last + 1..t.moves.len())
        .find(|&i| cuts_at(&t.moves[i], OP_FEED) && t.moves[i + 1..].first().is_some_and(|n| cuts_at(n, OP_FEED)))
        .expect("a raster line after the pass");
    (first, last, raster)
}

fn xy_dist_to_segment(p: Point3, a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + dx * t)).hypot(p.y - (a.y + dy * t))
}

#[test]
fn off_keeps_the_path_and_the_stamp_whatever_feed_is_saved() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(FinishPattern::Parallel, false, None));
    let (plain_stamp, (plain, _)) = (stamp(&world, &op), operation::generate(&world, &op, "Finish").unwrap());
    op.params = params(FinishPattern::Parallel, false, Some(PASS_FEED));
    let (saved_stamp, (saved, _)) = (stamp(&world, &op), operation::generate(&world, &op, "Finish").unwrap());
    assert_eq!(plain_stamp, saved_stamp, "an inert feed keeps the stamp");
    assert_eq!(plain.moves, saved.moves, "an inert feed changes no move");
    assert!(!plain.moves.iter().any(|m| cuts_at(m, PASS_FEED)), "no boundary pass when off");
    op.params = params(FinishPattern::Parallel, true, Some(PASS_FEED));
    assert_ne!(plain_stamp, stamp(&world, &op), "the pass moves the stamp");
    op.params = params(FinishPattern::Parallel, true, None);
    let auto = stamp(&world, &op);
    op.params = params(FinishPattern::Parallel, true, Some(PASS_FEED));
    assert_ne!(auto, stamp(&world, &op), "a stated feed moves the stamp");
}

/// #5623: the holder tilt takes the finished path, the pass included. Where
/// the holder is clear it changes no move, and each setting has its stamp.
#[test]
fn a_holder_tilt_keeps_the_pass_and_each_has_its_own_stamp() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(FinishPattern::Parallel, false, None));
    let mut read = |on: bool, tilt: Option<f64>| {
        op.params = params(FinishPattern::Parallel, on, on.then_some(PASS_FEED));
        if let OpParams::Finish3D { holder_tilt, .. } = &mut op.params { *holder_tilt = tilt }
        (stamp(&world, &op), operation::generate(&world, &op, "Finish").unwrap().0)
    };
    let all = [read(false, None), read(false, Some(30.0)), read(true, None), read(true, Some(30.0))];
    for (i, a) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|b| a.0 != b.0), "setting {i} shares its stamp");
    }
    assert!(all[3].1.moves.iter().any(|m| cuts_at(m, PASS_FEED)), "the pass is cut at its own feed");
    assert_eq!(all[2].1.moves, all[3].1.moves, "a clear holder changes no move");
}

#[test]
fn on_cuts_the_frame_first_at_its_feed_then_the_lines_without_a_retract() {
    let (world, mut h) = document();
    let op = operation_with(&world, &mut h, params(FinishPattern::Parallel, true, Some(PASS_FEED)));
    let (path, warnings) = operation::generate(&world, &op, "Finish").unwrap();
    let blocking: Vec<&Warning> = warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "the verifier blocks: {blocking:?}");
    assert!(path.notes.iter().any(|n| n.contains("boundary pass")), "the pass is named: {:?}", path.notes);
    let (first, last, raster) = split(&path);
    assert!(
        !path.moves[..first].iter().any(|m| cuts_at(m, OP_FEED)),
        "nothing is cut at the line feed before the boundary pass"
    );
    // The pass rides the frame: each of its points is on one side of the
    // rectangle its points span, and every later cut lies inside it.
    let pass: Vec<&Move> = path.moves[first..=last].iter().filter(|m| cuts_at(m, PASS_FEED)).collect();
    let (x0, x1) = pass.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), m| (a.min(m.to.x), b.max(m.to.x)));
    let (y0, y1) = pass.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), m| (a.min(m.to.y), b.max(m.to.y)));
    assert!(x1 - x0 > 20.0 - 1e-6 && y1 - y0 > 20.0 - 1e-6, "the pass spans the block: x {x0}..{x1}, y {y0}..{y1}");
    for m in &pass {
        let q = m.to;
        let on_side = [q.x - x0, x1 - q.x, q.y - y0, y1 - q.y].iter().any(|d| d.abs() < 1e-6);
        assert!(on_side, "a boundary point off the frame: {q:?}");
    }
    // The lines on the top (the waterline rings after them ride the flanks).
    for m in path.moves[raster..].iter().filter(|m| cuts_at(m, OP_FEED) && (m.to.z - TOP).abs() < 1e-6) {
        let q = m.to;
        assert!(q.x >= x0 - 1e-6 && q.x <= x1 + 1e-6 && q.y >= y0 - 1e-6 && q.y <= y1 + 1e-6, "a line outside the frame: {q:?}");
    }
    // The link: no rapid and no climb between the pass and the first line.
    let top = path.moves[last].to.z.max(path.moves[raster].from.z);
    for m in &path.moves[last + 1..raster] {
        assert_ne!(m.kind, MoveKind::Rapid, "the link retracts: {m:?}");
        assert!(m.to.z <= top + 1e-6, "the link climbs: {m:?}");
    }
}

#[test]
fn the_first_line_after_the_pass_engages_only_its_stepover() {
    let (world, mut h) = document();
    let op = operation_with(&world, &mut h, params(FinishPattern::Parallel, true, Some(PASS_FEED)));
    let (path, _) = operation::generate(&world, &op, "Finish").unwrap();
    let (first, last, raster) = split(&path);
    let segs: Vec<(Point3, Point3)> =
        path.moves[first..=last].iter().filter(|m| cuts_at(m, PASS_FEED)).map(|m| (m.from, m.to)).collect();
    let line: Vec<Point3> = path.moves[raster..].iter().take_while(|m| cuts_at(m, OP_FEED)).map(|m| m.to).collect();
    assert!(line.len() > 1, "a first raster line");
    for q in line {
        let d = segs.iter().map(|&(a, b)| xy_dist_to_segment(q, a, b)).fold(f64::INFINITY, f64::min);
        assert!(d <= STEP + 1e-6, "the first line at {q:?} stands {d:.4} mm from the pass, more than the stepover {STEP}");
    }
}

#[test]
fn the_pass_is_refused_by_name_on_another_pattern_and_for_a_bad_feed() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(FinishPattern::Parallel, false, None));
    for pattern in [FinishPattern::Waterline, FinishPattern::Scallop, FinishPattern::Radial] {
        op.params = params(pattern, true, None);
        let e = operation::generate(&world, &op, "Finish").expect_err("another pattern refuses the pass");
        assert!(e.to_string().contains("boundary pass runs on the one-direction Parallel raster only"), "{pattern:?}: {e}");
    }
    for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        assert!(!params(FinishPattern::Parallel, true, Some(bad)).is_sane(), "feed {bad} is refused early");
    }
    assert!(params(FinishPattern::Parallel, true, Some(PASS_FEED)).is_sane());
}

/// #6683 review: a flat end mill takes the shaped arm of `generate`, which
/// never reaches the Parallel raster. The pass must not vanish there.
#[test]
fn a_shaped_tool_refuses_the_pass_by_name() {
    const FLAT: &str = "EM-0600-4FL";
    let (world, mut h) = document_with(FLAT);
    let waterline = |on: bool| {
        let mut p = params(FinishPattern::Waterline, on, on.then_some(PASS_FEED));
        let OpParams::Finish3D { stepdown, stepover, .. } = &mut p else { panic!("expected the 3D Finish seed") };
        (*stepdown, *stepover) = (Some(STEP), None);
        p
    };
    h.execute(&world, CreateOperation::new(&world, "Finish", FLAT, SrcRef::Entity("part".into()), waterline(false)).unwrap());
    let entity = model::find_by_name(&world, "Finish").unwrap();
    let mut op = model::operation_of(&world, &entity).unwrap();
    let (plain, _) = operation::generate(&world, &op, "Finish").expect("the shaped Waterline cuts without the pass");
    assert!(!plain.moves.is_empty(), "the shaped Waterline cuts");
    op.params = waterline(true);
    let e = operation::generate(&world, &op, "Finish").expect_err("the shaped arm does not read the pass");
    let why = e.to_string();
    assert!(why.contains("cannot run yet with the boundary pass - turn it off"), "{why}");
    assert!(why.contains(FLAT), "the refusal names the tool: {why}");
}

/// #6683 review: the pass follows the rectangle around the raster lines.
/// Turned off the block's sides, that rectangle is not the edge of the top
/// face, so the operation is refused; along a side it still generates.
#[test]
fn a_turned_direction_refuses_the_pass_by_name() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(FinishPattern::Parallel, true, Some(PASS_FEED)));
    let turned = |angle: f64| {
        let mut p = params(FinishPattern::Parallel, true, Some(PASS_FEED));
        let OpParams::Finish3D { direction_angle, .. } = &mut p else { panic!("expected the 3D Finish seed") };
        *direction_angle = angle;
        p
    };
    for angle in [30.0, 45.0] {
        op.params = turned(angle);
        let e = operation::generate(&world, &op, "Finish").expect_err("a turned raster refuses the pass");
        let why = e.to_string();
        assert!(why.contains("3D Finish boundary pass") && why.contains("turn the boundary pass off"), "{angle}: {why}");
    }
    op.params = turned(30.0);
    let e = operation::generate(&world, &op, "Finish").expect_err("30 degrees").to_string();
    assert!(e.contains("does not cover the edge of the cut region"), "{e}");
    op.params = turned(90.0);
    let (path, _) = operation::generate(&world, &op, "Finish").expect("along the other side the pass covers the edge");
    assert!(path.moves.iter().any(|m| cuts_at(m, PASS_FEED)), "the pass is cut at 90 degrees");
}

#[test]
fn the_pass_rides_the_project_file() {
    let off = params(FinishPattern::Parallel, false, None);
    let wire = project::params_to_json(&off);
    assert_eq!(wire["finish3d"].get("boundary_pass"), None, "off stays off the wire: {wire}");
    assert_eq!(wire["finish3d"].get("boundary_feed"), None, "no feed stays off the wire: {wire}");
    assert_eq!(project::params_from_json(&wire).expect("an old file reads"), off, "absent is off");
    let on = params(FinishPattern::Parallel, true, Some(PASS_FEED));
    let wire = project::params_to_json(&on);
    assert_eq!(wire["finish3d"].get("boundary_pass").and_then(Value::as_bool), Some(true), "{wire}");
    assert_eq!(wire["finish3d"].get("boundary_feed").and_then(Value::as_f64), Some(PASS_FEED), "{wire}");
    assert_eq!(project::params_from_json(&wire).expect("reads back"), on);
}

/// #6683 review: the 'Do not touch' tower stands on the raster's left
/// edge. The area clip cuts the pass and the raster lines around it, and
/// the edge that the clip makes lies far from what is left of the pass:
/// the operation is refused by name, never cut with a part of the edge at
/// the full load. With the tower clear of the plate the same clip cuts
/// nothing, and the pass runs all four sides of the 80 mm plate.
#[test]
fn a_do_not_touch_tower_that_cuts_the_raster_refuses_the_pass_by_name() {
    let (dir, mut c, _, face, _, _) = setup_plate_and_tower("finish-boundary");
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600", "name": "Ball6" }));
    c.ok("move_model", json!({ "name": "tower", "position": [120.0, 0.0, 16.0] }));
    let op = c.ok("add_operation", json!({
        "kind": "3D Finish", "tool": "Ball6", "source": "plate",
        "params": {
            "stepover": 3.0, "tolerance": 0.05,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 9.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 }
        }
    }))["operation"].as_str().expect("Finish3D operation").to_owned();
    let edit = c.ok("edit_operation", json!({ "name": op, "params": { "boundary_pass": true, "boundary_feed": PASS_FEED } }));
    assert!(edit.to_string().contains("\"boundary_pass\":true"), "{edit}");
    // The tower's top face at z 20, centred on the plate's left edge.
    c.ok("move_model", json!({ "name": "tower", "position": [-40.0, 0.0, -4.0] }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": op, "clearance": 1.0, "picks": [{ "model": "tower", "id": face }]
    }));
    let why = c.refused("generate", json!({ "name": op }));
    assert!(why.contains("3D Finish boundary pass does not cover the edge of the cut region"), "{why}");
    assert!(why.contains("'Do not touch'") && why.contains("turn the boundary pass off"), "{why}");
    // Clear of the plate, the protected tower clips nothing.
    c.ok("move_model", json!({ "name": "tower", "position": [120.0, 0.0, -4.0] }));
    c.ok("generate", json!({ "name": op }));
    let file = dir.join("boundary.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = world::new_world();
    project::load(&w, &file).expect("load the cached Finish3D");
    let problems = operation::avoid::live_avoid_problems(&w);
    assert!(problems.is_empty(), "full-tool clearance check: {problems:?}");
    let entity = model::find_by_name(&w, &op).expect("Finish3D entity");
    let path = model::toolpath_of(&w, &entity).expect("Finish3D path").path;
    let len: f64 = path.moves.iter().filter(|m| cuts_at(m, PASS_FEED)).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum();
    assert!(len > 4.0 * 80.0 - 0.01, "the pass cuts {len:.3} mm of the 320 mm edge");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

/// #6683 review (Probe P2a_app): a 'Do not touch' tower centred on the
/// bottom edge clips line 0 in the middle while leaving line 0's corners
/// and exposing line 1 across the middle. Refused by name.
#[test]
fn a_bottom_edge_do_not_touch_tower_refuses_by_name() {
    let (dir, mut c, _, face, _, _) = setup_plate_and_tower("finish-boundary-bottom");
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600", "name": "Ball6" }));
    c.ok("move_model", json!({ "name": "tower", "position": [0.0, -48.5, -4.0] }));
    let op = c.ok("add_operation", json!({
        "kind": "3D Finish", "tool": "Ball6", "source": "plate",
        "params": {
            "stepover": 3.0, "tolerance": 0.05,
            "top_z": { "reference": "fixed", "offset": 10.0 },
            "bottom_z": { "reference": "fixed", "offset": 9.8 },
            "clearance_z": { "reference": "fixed", "offset": 50.0 },
            "retract_z": { "reference": "fixed", "offset": 45.0 }
        }
    }))["operation"].as_str().expect("Finish3D operation").to_owned();
    c.ok("edit_operation", json!({ "name": op, "params": { "boundary_pass": true, "boundary_feed": PASS_FEED } }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": op, "clearance": 1.0, "picks": [{ "model": "tower", "id": face }]
    }));
    let why = c.refused("generate", json!({ "name": op }));
    assert!(why.contains("3D Finish boundary pass does not cover the edge of the cut region"), "{why}");
    assert!(why.contains("'Do not touch'") && why.contains("turn the boundary pass off"), "{why}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

/// #6683 review (Probes P4a/P4b): CreateOperation, EditOperationParams
/// and MCP add/edit refuse non-positive `boundary_feed` by field name.
#[test]
fn a_bad_boundary_feed_refuses_by_field_name() {
    let (world, mut h) = document();
    for bad in [0.0, -5.0] {
        let e = CreateOperation::new(&world, "Bad", TOOL, SrcRef::Entity("part".into()), params(FinishPattern::Parallel, true, Some(bad)))
            .err()
            .expect("bad boundary_feed refused");
        assert!(e.to_string().contains("boundary_feed"), "{bad}: {e}");
    }
    let _op = operation_with(&world, &mut h, params(FinishPattern::Parallel, true, Some(PASS_FEED)));
    let e = EditOperationParams::new(&world, "Finish", params(FinishPattern::Parallel, true, Some(0.0)))
        .err()
        .expect("zero boundary_feed edit refused");
    assert!(e.to_string().contains("boundary_feed"), "{e}");

    let (dir, mut c, _, _, _, _) = setup_plate_and_tower("finish-boundary-feed");
    c.ok("add_tool", json!({ "catalog": "BN-0600", "name": "Ball6" }));
    let why_add = c.refused("add_operation", json!({
        "kind": "3D Finish", "tool": "Ball6", "source": "plate",
        "params": { "stepover": 2.0, "boundary_pass": true, "boundary_feed": 0.0 }
    }));
    assert!(why_add.contains("boundary_feed"), "{why_add}");
    let created = c.ok("add_operation", json!({
        "kind": "3D Finish", "tool": "Ball6", "source": "plate",
        "params": { "stepover": 2.0, "boundary_pass": true, "boundary_feed": PASS_FEED }
    }))["operation"].as_str().expect("op name").to_owned();
    let why_edit = c.refused("edit_operation", json!({
        "name": created, "params": { "boundary_feed": 0.0 }
    }));
    assert!(why_edit.contains("boundary_feed"), "{why_edit}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

