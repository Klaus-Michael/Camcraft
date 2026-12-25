//! #6956: the 2D generators (Contour, Pocket, Face, Adaptive) stop at a
//! cancel point at each level or ring, and count one progress step there.
//! A run with a clear flag gives the same path; a cancelled run gives
//! `GenError::Cancelled` and no path. Each check is counted, with no
//! sleep and no second thread: a cancel point in front of each level means
//! that a flag set during the job stops it before the next level.
//! Provenance: our own fixtures (rectangles, a channel with a pin).
//!
//! Gate map (#6956): covers camcraft_motion::cancel, camcraft_motion::progress, camcraft_motion::machining2d (contour, contour_avoid_emit, face, pocket_emit, level_walks, pocket_avoid, adaptive_troch).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use camcraft_motion::cancel::{Scope, inner_points_reached, points_reached};
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    AdaptiveTrochParams, ContourParams, FaceParams, GenError, Lead, PocketParams, PocketStrategy, Side,
    adaptive_trochoidal_with, contour, contour_avoid, face, pocket, pocket_avoid,
};
use camcraft_motion::progress::{self, Progress};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)])
            .expect("loop"),
    ])
    .expect("region")
}

fn flag(set: bool) -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(set))
}

fn contour_params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn face_params() -> FaceParams {
    FaceParams {
        holes: Default::default(),
        tool_diameter: 10.0,
        edge_over: [0.0; 2],
        stepover: 5.0,
        clearance_z: 15.0,
        cut_z: 2.0,
        top_z: Some(8.0),
        stepdown: Some(2.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        stock_top: None,
    }
}

fn pocket_params(strategy: PocketStrategy) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy,
        retract_z: Some(2.0),
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        blend_radius: None,
        links: Links::ROUGH3D,
    }
}

fn cutter() -> Cutter {
    Cutter::flat(&ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 8.0,
        shank_radius: 5.5,
        shank_len: 10.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    })
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1])
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let mut t = Vec::new();
    for q in [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (1, 5, 7, 3), (2, 6, 4, 0)] {
        t.extend(quad(q.0, q.1, q.2, q.3));
    }
    t
}

/// A pin that stands over the top in the east end of the 36 x 16 channel.
fn pin() -> AvoidSpec {
    AvoidSpec {
        items: vec![AvoidItem { label: "east pin".into(), tris: box_facets([28.0, 5.0, -10.0], [33.0, 11.0, 2.0]), edges: vec![] }],
        cutter: cutter(),
        clearance: 1.0,
    }
}

/// The three laws of a 2D cancel point, for one generator:
/// 1. a clear flag gives the same path, bit for bit;
/// 2. a watched run announces a total of at least `levels` steps, counts
///    each one at a cancel point, and so shows a percentage;
/// 3. a set flag refuses with `Cancelled` at the first cancel point (an
///    inner point of the adaptive planner counts too).
fn cancels_at_each_boundary(label: &str, levels: u64, run: impl Fn() -> Result<Toolpath, GenError>) {
    let plain = run().unwrap_or_else(|e| panic!("{label}: the fixture cuts without a scope: {e:?}"));
    {
        let _clear = Scope::install(flag(false));
        assert_eq!(run().as_ref(), Ok(&plain), "{label}: a clear flag cuts the same path");
    }
    let sink = Arc::new(Progress::new());
    let passed = {
        let _sink = progress::Scope::install(Arc::clone(&sink));
        let n0 = points_reached();
        assert_eq!(run().as_ref(), Ok(&plain), "{label}: a watched run cuts the same path");
        points_reached().wrapping_sub(n0)
    };
    let r = sink.reading();
    assert!(r.total >= levels, "{label}: {} steps announced, {levels} levels at least", r.total);
    assert_eq!(r.steps, r.total, "{label}: each announced step is counted");
    assert_eq!(passed, r.steps, "{label}: each step is a cancel point");
    assert!(r.percent.is_some(), "{label}: an announced total gives a percentage");
    let _scope = Scope::install(flag(true));
    let all = || points_reached().wrapping_add(inner_points_reached());
    let n0 = all();
    assert_eq!(run(), Err(GenError::Cancelled), "{label}: a set flag refuses with no path");
    assert_eq!(all().wrapping_sub(n0), 1, "{label}: it stops at the first cancel point");
}

#[test]
fn a_2d_contour_cancels_at_each_ring_of_each_level() {
    let reg = rect(-20.0, -20.0, 20.0, 20.0);
    cancels_at_each_boundary("contour", 3, || contour(&reg, &contour_params()));
}

#[test]
fn a_2d_contour_with_a_protected_item_cancels_at_each_ring_of_each_level() {
    let reg = rect(0.0, 0.0, 36.0, 16.0);
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "far pin".into(), tris: box_facets([80.0, 80.0, -10.0], [85.0, 85.0, 2.0]), edges: vec![] }],
        cutter: cutter(),
        clearance: 1.0,
    };
    cancels_at_each_boundary("contour avoid", 3, || contour_avoid(&reg, &contour_params(), &spec));
}

#[test]
fn a_face_cancels_at_each_level() {
    let reg = rect(0.0, 0.0, 40.0, 30.0);
    cancels_at_each_boundary("face", 3, || face(&reg, &face_params()));
}

#[test]
fn an_offset_pocket_cancels_at_each_level() {
    let reg = rect(0.0, 0.0, 36.0, 16.0);
    cancels_at_each_boundary("offset pocket", 3, || pocket(&reg, &pocket_params(PocketStrategy::OffsetRings)));
}

#[test]
fn an_adaptive_spiral_pocket_cancels_at_each_level() {
    let reg = rect(0.0, 0.0, 36.0, 16.0);
    cancels_at_each_boundary("adaptive spiral", 3, || pocket(&reg, &pocket_params(PocketStrategy::Adaptive)));
}

#[test]
fn a_pocket_with_a_protected_item_cancels_at_each_level() {
    let reg = rect(0.0, 0.0, 36.0, 16.0);
    let spec = pin();
    cancels_at_each_boundary("pocket avoid", 3, || pocket_avoid(&reg, &pocket_params(PocketStrategy::OffsetRings), &spec));
}

#[test]
fn a_trochoidal_adaptive_cancels_at_each_layout_of_each_level() {
    let reg = rect(0.0, 0.0, 36.0, 16.0);
    let t = AdaptiveTrochParams::default();
    cancels_at_each_boundary("trochoidal", 3, || adaptive_trochoidal_with(&reg, &pocket_params(PocketStrategy::Adaptive), &t));
}
