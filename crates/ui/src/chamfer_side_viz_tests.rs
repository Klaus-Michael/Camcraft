//! #6382: the side a 2D Chamfer's Auto resolved is drawn on the picked
//! rings in the viewport before Generate. The pins read the cached world
//! strokes the viewport projects, never pixels. The counting allocator
//! below pins that a still frame of the draw path costs no more than the
//! one memo hit the properties note makes (it clones nothing more).
//!
//! Provenance: our own display law over our own shell; no vendor material
//! consulted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use camcraft_app::commands::{DxfOptions, ImportDxf, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature};
use camcraft_app::machining2d::Side;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::*;
use crate::pick_highlight::{ResolvedHighlights, WorldPolyline};
use crate::state::{CommandKind, State};

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: forwards every call to the system allocator unchanged; it only
// counts allocations of the thread that turned the count on.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// How many allocations `f` makes on this thread (also the #6442 pins).
pub(crate) fn allocs(f: impl FnOnce()) -> u64 {
    ALLOCS.with(|n| n.set(0));
    COUNTING.with(|c| c.set(true));
    f();
    COUNTING.with(|c| c.set(false));
    ALLOCS.with(Cell::get)
}

const TOOL: &str = "CM-0600-90";
pub(super) const TOP: f64 = 10.0;
pub(super) const HALF: f64 = 20.0;
const SEGS: usize = 32;
pub(super) const CX: f64 = 5.0;
pub(super) const CY: f64 = -3.0;
pub(super) const R: f64 = 4.0;

/// A counter-clockwise outline, a bore, a clockwise square, an open run.
fn dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
     0\nCIRCLE\n8\nbore\n10\n60\n20\n40\n40\n10\n\
     0\nLWPOLYLINE\n8\ncwbox\n90\n4\n70\n1\n10\n150\n20\n100\n10\n150\n20\n130\n10\n180\n20\n130\n10\n180\n20\n100\n\
     0\nLWPOLYLINE\n8\nrun\n90\n3\n70\n0\n10\n200\n20\n20\n10\n230\n20\n20\n10\n230\n20\n50\n\
     0\nENDSEC\n0\nEOF\n"
}

fn state_with(layers: &[&str]) -> State {
    let mut st = State::new();
    st.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    st.pending.push_back(CommandKind::AddTool { name: TOOL.into(), tool });
    st.drain_actions();
    let cmd = ImportDxf::from_bytes(&st.world, None, "plate.dxf", dxf().as_bytes(), &DxfOptions::default()).expect("dxf");
    st.history.execute(&st.world, cmd);
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { top_z, clearance_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
    }
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Chamfer1".into(),
        tool: TOOL.into(),
        src: SrcRef::Selection(picks(layers)),
        params,
    });
    st.pending.push_back(CommandKind::Select(Some("Chamfer1".into())));
    st.drain_actions();
    st.sync_ops_ui();
    st
}

fn picks(layers: &[&str]) -> Vec<GeoSel> {
    layers.iter().map(|l| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer((*l).into()) }).collect()
}

pub(super) fn chamfer_state(layer: &str) -> State {
    state_with(&[layer])
}

fn repick(st: &mut State, layers: &[&str]) {
    st.pending.push_back(CommandKind::SetOperationGeometry { name: "Chamfer1".into(), items: picks(layers) });
    st.drain_actions();
    st.sync_ops_ui();
}

/// The centre_pick_tests plate (a `2*HALF` square, z 0..TOP, centred on
/// (CX, CY), a round hole of radius `R` in `SEGS` chords), mirrored in X
/// when `mirror`: the chamfer.rs recipe that turns the ring the other way.
fn holed_plate(mirror: bool) -> Mesh {
    let ang = |k: usize| std::f64::consts::TAU * (k % SEGS) as f64 / SEGS as f64;
    let outer = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        let m = HALF / c.abs().max(s.abs());
        Point3::new(CX + m * c, CY + m * s, z)
    };
    let inner = |k: usize, z: f64| {
        let (s, c) = ang(k).sin_cos();
        Point3::new(CX + R * c, CY + R * s, z)
    };
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for k in 0..SEGS {
        let n = k + 1;
        quad(outer(k, TOP), outer(n, TOP), inner(n, TOP), inner(k, TOP));
        quad(inner(k, 0.0), inner(n, 0.0), outer(n, 0.0), outer(k, 0.0));
        quad(outer(k, 0.0), outer(n, 0.0), outer(n, TOP), outer(k, TOP));
        quad(inner(k, TOP), inner(n, TOP), inner(n, 0.0), inner(k, 0.0));
    }
    if mirror {
        let m = |p: Point3| Point3::new(-p.x, p.y, p.z);
        for t in &mut f { *t = Triangle::new(m(t.a), m(t.c), m(t.b)); }
    }
    Mesh::from_facets(f)
}

/// The plate as a model, with a Chamfer2D on its top bore rim.
pub(super) fn model_state(mirror: bool) -> State {
    let mut st = State::new();
    st.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    st.pending.push_back(CommandKind::AddTool { name: TOOL.into(), tool });
    st.drain_actions();
    st.history.execute(&st.world, ImportModel::from_mesh("part", holed_plate(mirror)));
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { top_z, clearance_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
    }
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Chamfer1".into(),
        tool: TOOL.into(),
        src: SrcRef::Selection(rim_picks(&st, if mirror { -CX } else { CX })),
        params,
    });
    st.pending.push_back(CommandKind::Select(Some("Chamfer1".into())));
    st.drain_actions();
    st.sync_ops_ui();
    st
}

/// The closed chain that runs round the bore at the plate's top, as a pick.
fn rim_picks(st: &State, cx: f64) -> Vec<GeoSel> {
    let e = model::find_by_name(&st.world, "part").expect("part");
    let f = model::features_of(&st.world, &e).expect("features");
    let mut picks = Vec::new();
    for c in feature::chains(&f) {
        let pts = feature::chain_points(&f, &c);
        if c.closed && !pts.is_empty() && pts.iter().all(|p| (p[2] - TOP).abs() < 1e-9 && (p[0] - cx).hypot(p[1] - CY) < R + 1e-3) {
            picks.push(GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) });
        }
    }
    assert!(!picks.is_empty(), "the bore rim is one closed chain");
    picks
}

/// The summed signed area of the picked ring's stored point order: its own sense.
fn ring_winding(st: &State) -> f64 {
    let hl = pick_highlight::resolved_selected(st);
    hl.polylines.iter().filter(|p| p.closed).map(|p| {
        (0..p.pts.len()).map(|k| {
            let (a, b) = (p.pts[k], p.pts[(k + 1) % p.pts.len()]);
            a[0] * b[1] - b[0] * a[1]
        }).sum::<f64>()
    }).sum()
}

/// The verdict the properties note reads, for the committed picks.
pub(super) fn side_of(st: &State) -> Option<bool> {
    let op = model::find_by_name(&st.world, "Chamfer1").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    operation::contour_auto_side(&st.world, op.setup.as_deref(), &op.src, &st.op_ui.params)
}

fn set_side(st: &mut State, side: Side) {
    if let OpParams::Chamfer2D { side: s, .. } = &mut st.op_ui.params {
        *s = side;
    }
}

/// How many arrows point into the ring, and how many out of it, given the
/// ring's centre (the shaft runs from its foot to its tip).
pub(super) fn into_and_out(strokes: &[Stroke3], c: [f64; 2]) -> (usize, usize) {
    let (mut into, mut out) = (0, 0);
    for (a, b) in strokes.iter().step_by(3) {
        let (da, db) = ((a[0] - c[0]).hypot(a[1] - c[1]), (b[0] - c[0]).hypot(b[1] - c[1]));
        if db < da {
            into += 1;
        } else {
            out += 1;
        }
    }
    (into, out)
}

pub(super) fn ring_hl(id: u64, pts: &[[f64; 3]], closed: bool) -> ResolvedHighlights {
    ResolvedHighlights { id, polylines: vec![WorldPolyline { pts: pts.to_vec(), closed }], vertices: Vec::new() }
}

pub(super) const SQUARE_CCW: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 20.0, 0.0], [0.0, 20.0, 0.0]];

#[test]
fn the_arrows_follow_the_side_auto_resolved_on_each_ring() {
    for (layer, centre, want) in [("bore", [60.0, 40.0], true), ("outer", [60.0, 40.0], false)] {
        let st = chamfer_state(layer);
        let side = side_of(&st).unwrap_or_else(|| panic!("{layer}: Auto resolves a side"));
        assert_eq!(side, want, "{layer}: a bore reads Inside, an outline Outside");
        let strokes = strokes(&st);
        assert!(!strokes.is_empty(), "{layer}: the picked ring carries arrows");
        assert_eq!(strokes.len() % 3, 0, "{layer}: a shaft and two head strokes each");
        let (into, out) = into_and_out(&strokes, centre);
        if side {
            assert!(into > 0 && out == 0, "{layer}: Inside points into the ring ({into} in, {out} out)");
        } else {
            assert!(out > 0 && into == 0, "{layer}: Outside points out of the ring ({into} in, {out} out)");
        }
    }
}

/// A clockwise ring (the reversed pick): the arrows still lie on the true
/// inside or outside, since the side is read off the ring's own winding.
#[test]
fn a_clockwise_ring_points_the_same_way_in_space() {
    let cw: Vec<[f64; 3]> = SQUARE_CCW.iter().rev().copied().collect();
    let c = [10.0, 10.0];
    for (inside, ring) in [(true, &cw), (false, &cw), (true, &SQUARE_CCW.to_vec()), (false, &SQUARE_CCW.to_vec())] {
        let strokes = build_of(&ring_hl(1, ring, true), inside);
        assert!(!strokes.is_empty());
        let (into, out) = into_and_out(&strokes, c);
        if inside {
            assert!(into > 0 && out == 0, "inside: {into} in, {out} out");
        } else {
            assert!(out > 0 && into == 0, "outside: {into} in, {out} out");
        }
    }
}

/// #6867: the Auto verdict on a modelled bore rim, and the arrows it
/// draws, on both windings. The mirror turns one ring clockwise, so
/// forcing `left_is_in` to true flips its arrows out and this goes red.
#[test]
fn a_modelled_bored_ring_draws_its_arrows_into_the_ring() {
    for mirror in [false, true] {
        let st = model_state(mirror);
        assert_eq!(side_of(&st), Some(true), "mirrored {mirror}: the bore rim reads Inside");
        let strokes = strokes(&st);
        assert!(!strokes.is_empty(), "mirrored {mirror}: the picked ring carries arrows");
        let (into, out) = into_and_out(&strokes, [if mirror { -CX } else { CX }, CY]);
        assert!(into > 0 && out == 0, "mirrored {mirror}: Into points into the ring ({into} in, {out} out)");
    }
}

/// #6867: a reversed model ring reads the same side as the forward ring.
/// The mirror turns the ring the other way round; both still resolve Inside.
#[test]
fn a_reversed_model_ring_reads_the_same_side_as_the_forward_ring() {
    let (fwd, rev) = (model_state(false), model_state(true));
    assert_eq!(side_of(&rev), side_of(&fwd), "the reversed ring reads the same side");
    assert_eq!(side_of(&fwd), Some(true), "the bore rim reads Inside");
    assert!((ring_winding(&fwd) > 0.0) != (ring_winding(&rev) > 0.0), "the two rings run opposite ways round");
    for (st, cx) in [(&fwd, CX), (&rev, -CX)] {
        let (into, out) = into_and_out(&strokes(st), [cx, CY]);
        assert!(into > 0 && out == 0, "centre {cx}: Into points into the ring ({into} in, {out} out)");
    }
}

/// The importer turns a drawn clockwise polyline counter-clockwise, so a
/// clockwise ring reaches `build` only from a model edge: the arm is pinned
/// on `build` itself above.
#[test]
fn an_open_run_a_tilted_ring_and_a_degenerate_ring_draw_nothing() {
    assert!(build_of(&ring_hl(1, &SQUARE_CCW, false), true).is_empty(), "an open chain");
    assert!(build_of(&ring_hl(1, &SQUARE_CCW[..2], true), true).is_empty(), "two points");
    let tilted = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 20.0, 10.0], [0.0, 20.0, 10.0]];
    assert!(build_of(&ring_hl(1, &tilted, true), true).is_empty(), "a tilted ring has no XY side");
    // The flat test is about spread, not level: a ring at Z 7.5 draws, and
    // the edge of the tolerance decides.
    let at = |z0: f64, dz: f64| [[0.0, 0.0, z0], [20.0, 0.0, z0], [20.0, 20.0, z0 + dz], [0.0, 20.0, z0]];
    assert!(!build_of(&ring_hl(1, &at(7.5, 0.0), true), true).is_empty(), "a flat ring at Z 7.5 draws");
    assert!(!build_of(&ring_hl(1, &at(7.5, 0.9e-4), true), true).is_empty(), "a spread just inside the tolerance (1e-4) still draws");
    assert!(build_of(&ring_hl(1, &at(7.5, 1.1e-4), true), true).is_empty(), "a spread just past the tolerance draws nothing");
    let line = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]];
    assert!(build_of(&ring_hl(1, &line, true), true).is_empty(), "a ring of no area");
    let st = chamfer_state("run");
    assert!(strokes(&st).is_empty(), "a picked open run draws nothing");
}

#[test]
fn a_refused_verdict_draws_nothing() {
    let st = state_with(&["bore", "outer"]);
    assert_eq!(side_of(&st), None, "rings that disagree give no verdict");
    assert!(strokes(&st).is_empty(), "no verdict, no arrows");
}

#[test]
fn the_cache_key_is_the_outline_and_the_verdict() {
    let mut slot = SideSlot::default();
    let a = cached_of(&mut slot, &ring_hl(1, &SQUARE_CCW, true), true);
    assert_eq!(slot.builds, 1);
    let again = cached_of(&mut slot, &ring_hl(1, &SQUARE_CCW, true), true);
    assert!(Arc::ptr_eq(&a, &again) && slot.builds == 1, "the same input reads the cache");
    let flipped = cached_of(&mut slot, &ring_hl(1, &SQUARE_CCW, true), false);
    assert_eq!(slot.builds, 2, "a new verdict rebuilds");
    assert_ne!(*a, *flipped, "and the arrows turn");
    cached_of(&mut slot, &ring_hl(2, &SQUARE_CCW, true), false);
    assert_eq!(slot.builds, 3, "a new outline rebuilds");
}

#[test]
fn a_changed_pick_or_side_moves_the_arrows_on_one_state() {
    let mut st = chamfer_state("bore");
    let bore = strokes(&st);
    let b0 = pick_highlight::lock(&st).side.builds;
    repick(&mut st, &["outer"]);
    let outer = strokes(&st);
    assert_eq!(pick_highlight::lock(&st).side.builds, b0 + 1, "a new pick builds once");
    assert_ne!(*bore, *outer, "and the arrows follow the new ring");
    set_side(&mut st, Side::Inside);
    assert!(strokes(&st).is_empty(), "a side the user chose is the page's word, no Auto arrows");
    set_side(&mut st, Side::Auto);
    assert_eq!(*strokes(&st), *outer, "Auto again draws the same arrows");
}

#[test]
fn a_still_frame_of_the_draw_path_builds_nothing_and_clones_no_operation() {
    let st = chamfer_state("bore");
    let mut marks = 0;
    for_each_mark(&st, 1.5, |_, _, _| marks += 1); // warm: one build
    assert!(marks > 0, "the arrows project to the screen");
    let builds = pick_highlight::lock(&st).side.builds;
    let walks = operation::selection_walks();
    // The floor: the one memo hit the properties note makes each frame, and
    // the selection outline's own per-frame key read. More than that is a
    // clone of the operation.
    let op = model::find_by_name(&st.world, "Chamfer1").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let floor = allocs(|| {
        let _ = operation::contour_auto_side(&st.world, op.setup.as_deref(), &op.src, &st.op_ui.params);
        let _ = pick_highlight::resolved_selected(&st);
    });
    let frame = allocs(|| {
        for_each_mark(&st, 1.5, |_, _, _| {});
    });
    assert_eq!(pick_highlight::lock(&st).side.builds, builds, "a still frame builds no arrows");
    assert_eq!(operation::selection_walks(), walks, "a still frame walks no selection");
    assert!(frame <= floor, "the draw path allocates {frame}, the memo hit and the outline read {floor}: it clones more");
}

#[test]
fn a_non_auto_chamfer_costs_a_frame_nothing() {
    let mut st = chamfer_state("bore");
    set_side(&mut st, Side::Outside);
    assert_eq!(allocs(|| for_each_mark(&st, 1.5, |_, _, _| {})), 0);
}
