//! 3D Finish Waterline with a flat end mill and a bull-nose (#1531),
//! over the command surface: a filleted step plans at the stated
//! stepdown, its wall pass sits at the planner's contact pad, verify
//! measures the rest (the step marks are a scallop note) and the program
//! posts; a convex fillet into a top is followed the same way; a vertical
//! corner tighter than the cutter is reported as rest the cutter cannot
//! form, which holds the post; and every other pattern refuses those
//! tools by name, saying which pattern cuts with them.
//!
//! Provenance: our own synthetic parts (a step with a concave fillet,
//! extruded; a block edge with a convex fillet, extruded; an L with a
//! filleted inside corner, extruded); no vendor material consulted.
//!
//! Gate map (M4.4): covers app::operation (finish3d_tool, finish3d_shaped,
//! the 3D Finish arm), motion::finishing3d (shaped_waterline),
//! sim::verify (law (f) with a flat or bull-nose cutter, shaped_rest) and
//! app::posting (the post of a clean path, the hold on unformed rest).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::posting;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The part's section in XZ, counter-clockwise: a floor at z 4 for
/// x 0..10, an R3 concave fillet to a wall at x 13, and a top at z 12.
/// `n` chords on the fillet. Every point sees (20, 0), the first one.
fn section(n: usize) -> Vec<(f64, f64)> {
    let mut s = vec![(20.0, 0.0), (20.0, 12.0), (13.0, 12.0)];
    for i in 0..=n {
        let t = std::f64::consts::FRAC_PI_2 * (i as f64) / (n as f64);
        s.push((10.0 + 3.0 * t.cos(), 7.0 - 3.0 * t.sin()));
    }
    s.extend([(0.0, 4.0), (0.0, 0.0)]);
    s
}

/// The step's section extruded along Y from 0 to 20: one closed solid.
fn step_facets() -> Vec<Triangle> {
    // 24 chords: a crease of 3.75 degrees, which a 1 mm corner forms to
    // within 0.0006 mm. At 6 chords (15 degrees) a bull-nose reports its
    // creases as rest it cannot form (0.019 mm), true of that mesh.
    extrude(&section(24))
}

/// A section in XZ, counter-clockwise, extruded along Y from 0 to 20.
/// Every point must see the first one (the end caps are fans from it).
fn extrude(poly: &[(f64, f64)]) -> Vec<Triangle> {
    let (y0, y1) = (0.0, 20.0);
    let m = poly.len();
    let mut tris = Vec::new();
    let (x0, z0) = poly[0];
    for i in 1..(m - 1) {
        let (xa, za) = poly[i];
        let (xb, zb) = poly[i + 1];
        tris.push(Triangle::new(p3(x0, y0, z0), p3(xa, y0, za), p3(xb, y0, zb)));
        tris.push(Triangle::new(p3(x0, y1, z0), p3(xb, y1, zb), p3(xa, y1, za)));
    }
    for i in 0..m {
        let (ax, az) = poly[i];
        let (bx, bz) = poly[(i + 1) % m];
        tris.push(Triangle::new(p3(ax, y0, az), p3(ax, y1, az), p3(bx, y1, bz)));
        tris.push(Triangle::new(p3(ax, y0, az), p3(bx, y1, bz), p3(bx, y0, bz)));
    }
    tris
}

fn finish(pattern: FinishPattern, stepdown: Option<f64>) -> OpParams {
    finish_between(pattern, stepdown, 11.0, 4.0)
}

fn finish_between(pattern: FinishPattern, stepdown: Option<f64>, top: f64, bottom: f64) -> OpParams {
    OpParams::Finish3D {
        pattern,
        direction_angle: 0.0,
        pass_start: Default::default(),
        stepover: None,
        tolerance: 0.01,
        chord_tolerance: None, stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown,
        holder_tilt: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    }
}

/// The step, its bounding stock, the named catalog tool and a setup.
fn world_with(tool: &str) -> (World, History) {
    world_of(step_facets(), 12.0, tool)
}

/// A part named "step" (whatever its shape) on a 20 x 20 stock box of
/// height `dz`, the named catalog tool and a setup.
fn world_of(facets: Vec<Triangle>, dz: f64, tool: &str) -> (World, History) {
    let world: World = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("step", Mesh::from_facets(facets)));
    let at = Location { pos: p3(0.0, 0.0, 0.0), ..Default::default() };
    let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let def = catalog().into_iter().find(|(n, _)| *n == tool).expect("catalog tool").1;
    h.execute(&world, AddTool::new(&world, tool, def).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    (world, h)
}

/// A Waterline "WL" on `(world, h)` with `params`, generated.
fn generate_in(world: &World, h: &mut History, tool: &str, params: OpParams) -> Toolpath {
    let src = SrcRef::Entity("step".into());
    h.execute(world, CreateOperation::new(world, "WL", tool, src, params).expect("Waterline takes the tool"));
    h.execute(world, GenerateOperation::new(world, "WL").expect("generate"));
    let e = model::find_by_name(world, "WL").expect("op");
    model::toolpath_of(world, &e).expect("cached path")
}

fn generate(tool: &str) -> (World, Toolpath) {
    let (world, mut h) = world_with(tool);
    let t = generate_in(&world, &mut h, tool, finish(FinishPattern::Waterline, Some(1.0)));
    (world, t)
}

/// The levels cut, top down: every Z of a level feed.
fn levels(t: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = t
        .path
        .moves
        .iter()
        .filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.from.z == m.to.z)
        .map(|m| m.to.z)
        .collect();
    z.sort_by(|a, b| b.total_cmp(a));
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    z
}

fn assert_clear(tool: &str, corner_r: f64) {
    let (world, t) = generate(tool);
    // Every level from Top (11) to Bottom (4) at the stated 1 mm, with
    // straight moves only.
    let want = [11.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0];
    let got = levels(&t);
    assert_eq!(got.len(), want.len(), "{tool}: levels {got:?}");
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9), "{tool}: levels {got:?}");
    assert!(!t.path.has_arcs(), "{tool}: straight moves only");
    // The wall pass: at every level over the fillet (z 8 to 11) the pass
    // nearest the wall at x 13 runs along Y with the cutter's side at
    // the planner's contact pad (0.0005 mm) off the wall, less at most
    // the pad's own chord and rounding budget (0.000392 mm): never in it.
    for z in [8.0, 9.0, 10.0, 11.0] {
        let x = t
            .path
            .moves
            .iter()
            .filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9)
            .filter(|m| (m.from.x - m.to.x).abs() < 1e-9 && (m.from.y - m.to.y).abs() > 1.0 && m.to.x < 13.0)
            .map(|m| m.to.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let gap = (13.0 - 3.0) - x;
        assert!((0.0005 - 0.000392..=0.0005 + 1e-9).contains(&gap), "{tool}: wall gap {gap} at z {z}");
    }
    assert_measured_and_posts(&world, &t, tool, corner_r);
}

/// Verify's verdict on a clean flat or bull-nose Waterline, and its post.
fn assert_measured_and_posts(world: &World, t: &Toolpath, tool: &str, corner_r: f64) {
    // Verify measures the rest: no gouge, rapid, reach or rest finding
    // holds the post. Before #1531's rest law the rest was reported
    // unmeasured (`RestUnjudged`), which held it.
    let blocking: Vec<&Warning> = t.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "{tool}: {blocking:?}");
    // The step marks between levels are a quality note, over the
    // tolerance (0.01 mm) and within the stated stepdown (1 mm) plus the
    // corner radius.
    let marks: Vec<f64> = t
        .warnings
        .iter()
        .filter_map(|w| match w {
            Warning::Scallop { mm, .. } => Some(*mm),
            _ => None,
        })
        .collect();
    let bound = 1.0 + corner_r + 0.01;
    assert!(!marks.is_empty() && marks.iter().all(|mm| (0.01..=bound).contains(mm)), "{tool}: {:?}", t.warnings);
    let posted = posting::post_setup_unwritten(world).expect("the clean Waterline posts");
    assert!(!posted.program.is_empty(), "{tool}: G-code");
}

/// A block edge with a convex fillet, in XZ: a floor at z 4 for x 10..20,
/// a wall at x 10 up to z 9, an R3 convex fillet (centre (7, 9)) in `n`
/// chords to a top at z 12 for x 0..7. Every point sees (0, 0).
fn convex_section(n: usize) -> Vec<(f64, f64)> {
    let mut s = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 4.0), (10.0, 4.0)];
    for i in 0..=n {
        let t = std::f64::consts::FRAC_PI_2 * (i as f64) / (n as f64);
        s.push((7.0 + 3.0 * t.cos(), 9.0 + 3.0 * t.sin()));
    }
    s.push((0.0, 12.0));
    s
}

/// The issue's own case: the cutter follows a convex fillet into a top.
/// The levels over it (z 9 to 11) step around the round, and the step
/// over the highest level (z 11 to the top at 12) is bounded as a step
/// mark, as between two levels. The wall pass below the round sits at the
/// contact pad, nothing is named as rest the cutter cannot form, and the
/// program posts. Bottom is z 5, over the sharp corner of the floor and
/// the wall, which a bull-nose cannot form (the L pins hold that case).
fn assert_follows_convex(tool: &str, corner_r: f64) {
    let (world, mut h) = world_of(extrude(&convex_section(24)), 12.0, tool);
    let t = generate_in(&world, &mut h, tool, finish_between(FinishPattern::Waterline, Some(1.0), 11.0, 5.0));
    let got = levels(&t);
    let want = [11.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0];
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9), "{tool}: levels {got:?}");
    for z in [5.0, 6.0, 7.0, 8.0] {
        let x = t
            .path
            .moves
            .iter()
            .filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9)
            .filter(|m| (m.from.x - m.to.x).abs() < 1e-9 && (m.from.y - m.to.y).abs() > 1.0 && m.to.x > 10.0)
            .map(|m| m.to.x)
            .fold(f64::INFINITY, f64::min);
        let gap = x - (10.0 + 3.0);
        assert!((0.0005 - 0.000392..=0.0005 + 1e-9).contains(&gap), "{tool}: wall gap {gap} at z {z}");
    }
    assert!(!t.warnings.iter().any(|w| matches!(w, Warning::RestUnformed { .. })), "{tool}: {:?}", t.warnings);
    assert_measured_and_posts(&world, &t, tool, corner_r);
}

#[test]
fn a_flat_end_mill_follows_a_convex_fillet_and_posts() {
    assert_follows_convex("EM-0600-4FL", 0.0);
}

#[test]
fn a_bull_nose_follows_a_convex_fillet_and_posts() {
    assert_follows_convex("BB-0600-R1", 1.0);
}

/// An L, extruded along Z from 0 to 10: the outline x 0..20 by y 0..8
/// joined to x 0..8 by y 0..20, its inside corner filleted at R2 (centre
/// (10, 10)) with `n` chords. Counter-clockwise.
fn l_outline(n: usize) -> Vec<(f64, f64)> {
    let mut s = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 8.0)];
    for i in 0..=n {
        let a = -std::f64::consts::FRAC_PI_2 - std::f64::consts::FRAC_PI_2 * (i as f64) / (n as f64);
        s.push((10.0 + 2.0 * a.cos(), 10.0 + 2.0 * a.sin()));
    }
    s.extend([(8.0, 20.0), (0.0, 20.0)]);
    s
}

fn l_facets() -> Vec<Triangle> {
    let poly = l_outline(8);
    let (z0, z1) = (0.0, 10.0);
    let m = poly.len();
    let mut tris = Vec::new();
    // Fan from the first vertex: every vertex of the L sees (0, 0).
    let (x0, y0) = poly[0];
    for i in 1..(m - 1) {
        let (xa, ya) = poly[i];
        let (xb, yb) = poly[i + 1];
        tris.push(Triangle::new(p3(x0, y0, z0), p3(xb, yb, z0), p3(xa, ya, z0)));
        tris.push(Triangle::new(p3(x0, y0, z1), p3(xa, ya, z1), p3(xb, yb, z1)));
    }
    for i in 0..m {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[(i + 1) % m];
        tris.push(Triangle::new(p3(ax, ay, z0), p3(bx, by, z0), p3(bx, by, z1)));
        tris.push(Triangle::new(p3(ax, ay, z0), p3(bx, by, z1), p3(ax, ay, z1)));
    }
    tris
}

/// A 6 mm cutter cannot form an R2 inside corner. Touching both walls,
/// its side stands 3(sqrt 2 - 1) = 1.243 mm from the sharp corner on the
/// bisector; the fillet stands 2(sqrt 2 - 1) = 0.828 mm: 0.414 mm is left
/// that the cutter could not take without cutting a wall. Verify names it
/// (`RestUnformed`) and the post is held. Before the rest law the rest
/// was only reported unmeasured.
fn assert_unformed(tool: &str) {
    let (world, mut h) = world_of(l_facets(), 10.0, tool);
    let t = generate_in(&world, &mut h, tool, finish_between(FinishPattern::Waterline, Some(1.0), 9.0, 2.0));
    assert!(!t.warnings.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{tool}: {:?}", t.warnings);
    let unformed: Vec<f64> = t
        .warnings
        .iter()
        .filter_map(|w| match w {
            Warning::RestUnformed { mm, .. } => Some(*mm),
            _ => None,
        })
        .collect();
    assert_eq!(unformed.len(), 1, "{tool}: {:?}", t.warnings);
    // The chords stand inside the arc, so a little less than 0.414 mm.
    assert!((0.38..=0.42).contains(&unformed[0]), "{tool}: {unformed:?}");
    let shown = t.warnings.iter().find(|w| matches!(w, Warning::RestUnformed { .. })).expect("named").to_string();
    assert!(shown.contains("cannot form the model"), "{shown}");
    let Err(why) = posting::post_setup_unwritten(&world) else {
        panic!("{tool}: unformed rest holds the post");
    };
    assert!(why.contains("cannot form"), "{tool}: {why}");
}

#[test]
fn a_flat_end_mill_names_the_corner_it_cannot_form_and_holds_the_post() {
    assert_unformed("EM-0600-4FL");
}

#[test]
fn a_bull_nose_names_the_corner_it_cannot_form_and_holds_the_post() {
    assert_unformed("BB-0600-R1");
}

/// Before #1531 the tool law refused both tools at creation, and the
/// 3D Finish arm refused any tool but a ball-nose; then verify left the
/// rest unmeasured, which held the post.
#[test]
fn a_flat_end_mill_waterline_plans_clear_at_its_stepdown_and_posts() {
    assert_clear("EM-0600-4FL", 0.0);
}

#[test]
fn a_bull_nose_waterline_plans_clear_at_its_stepdown_and_posts() {
    assert_clear("BB-0600-R1", 1.0);
}

/// Before #1531 the refusal named only the ball-nose; now it names the
/// pattern that cuts with the tool, at creation and at a pattern edit.
#[test]
fn another_pattern_refuses_a_flat_tool_and_names_waterline() {
    let (world, mut h) = world_with("EM-0600-4FL");
    let src = SrcRef::Entity("step".into());
    let Err(err) = CreateOperation::new(&world, "P", "EM-0600-4FL", src.clone(), finish(FinishPattern::Parallel, None))
    else {
        panic!("a flat end mill cannot cut the Parallel pattern");
    };
    let msg = err.to_string();
    assert!(msg.contains("Parallel pattern") && msg.contains("pick the Waterline pattern"), "{msg}");
    let made = CreateOperation::new(&world, "WL", "EM-0600-4FL", src, finish(FinishPattern::Waterline, Some(1.0)));
    h.execute(&world, made.expect("Waterline takes the flat end mill"));
    let Err(err) = EditOperationParams::new(&world, "WL", finish(FinishPattern::Contour, Some(1.0))) else {
        panic!("a pattern edit meets the same door");
    };
    assert!(err.to_string().contains("pick the Waterline pattern"), "{err}");
}

/// A flat or bull-nose Waterline needs a stated stepdown, and a ball
/// refuses one: each by name, at generation, leaving no path.
#[test]
fn the_stepdown_is_stated_for_a_flat_tool_and_refused_for_a_ball() {
    for (tool, stepdown, want) in [("EM-0600-4FL", None, "set the stepdown"), ("BN-0600", Some(1.0), "clear the stepdown")] {
        let (world, mut h) = world_with(tool);
        let made = CreateOperation::new(&world, "WL", tool, SrcRef::Entity("step".into()), finish(FinishPattern::Waterline, stepdown));
        h.execute(&world, made.expect("created"));
        let Err(err) = GenerateOperation::new(&world, "WL") else {
            panic!("{tool}: generation must refuse");
        };
        assert!(err.to_string().contains(want), "{tool}: {err}");
        let e = model::find_by_name(&world, "WL").expect("op");
        assert!(model::toolpath_of(&world, &e).is_none(), "{tool}: no path is left behind");
    }
}

/// #5623: the holder tilt turns the tool about a ball's centre. A flat end
/// mill and a bull-nose have none, so a stated tilt is refused by name at
/// generation and leaves no path - never dropped from the cut unsaid.
#[test]
fn a_holder_tilt_is_refused_for_a_flat_tool_and_a_bull_nose_by_name() {
    for tool in ["EM-0600-4FL", "BB-0600-R1"] {
        let (world, mut h) = world_with(tool);
        let mut params = finish(FinishPattern::Waterline, Some(1.0));
        if let OpParams::Finish3D { holder_tilt, .. } = &mut params {
            *holder_tilt = Some(30.0);
        }
        let made = CreateOperation::new(&world, "WL", tool, SrcRef::Entity("step".into()), params);
        h.execute(&world, made.expect("created"));
        let Err(err) = GenerateOperation::new(&world, "WL") else {
            panic!("{tool}: generation must refuse the tilt");
        };
        let msg = err.to_string();
        assert!(msg.contains(tool) && msg.contains("holder tilt") && msg.contains("ball-nose"), "{tool}: {msg}");
        let e = model::find_by_name(&world, "WL").expect("op");
        assert!(model::toolpath_of(&world, &e).is_none(), "{tool}: no path is left behind");
    }
}
