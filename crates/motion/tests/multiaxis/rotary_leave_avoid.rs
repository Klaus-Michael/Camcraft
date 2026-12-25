//! "Do not touch" with a stock to leave on Rotary Parallel (#7407 with
//! #7409), on a round bar laid on +x with a protected patch of its own
//! skin. The kernel plans the ball grown by the allowance `s`, and the
//! spec's clearance already carries `s`: the real ball on the planned
//! centres keeps the spec's clearance from the patch, the full real
//! tool is proved clear, the cut stops no further out than that (`s` is
//! counted once), and the bar keeps its allowance. At 0 the entry is the
//! keep-out entry itself; with nothing protected it is the leave entry,
//! move for move.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    axis, lay_down, leave_note, rotary_parallel_leave_avoiding, rotary_parallel_over_stated,
    rotary_parallel_over_stated_avoiding, AxisControl, RadialHeights,
};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, AVOID_VERIFY_TOL};
use camcraft_sim::stock_sim::dist_seg_tri;

/// The real ball radius, the allowance and the user's clearance.
const R: f64 = 3.0;
const S: f64 = 1.0;
const CLEAR: f64 = 0.5;
const BAR_R: f64 = 10.0;

/// A round bar R 10 along +x from 0 to 60, in 4 mm rings of 48 facet
/// pairs, with its end caps.
fn bar() -> Vec<Triangle> {
    let n = 48usize;
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for j in 0..n {
        for k in 0..15 {
            let (x0, x1) = (4.0 * k as f64, 4.0 * (k + 1) as f64);
            let (a1, a2, b1, b2) = (v(j, BAR_R, x0), v(j + 1, BAR_R, x0), v(j, BAR_R, x1), v(j + 1, BAR_R, x1));
            t.push(Triangle::new(a1, a2, b2));
            t.push(Triangle::new(a1, b2, b1));
        }
        t.push(Triangle::new(v(j, 0.0, 0.0), v(j + 1, BAR_R, 0.0), v(j, BAR_R, 0.0)));
        t.push(Triangle::new(v(j, 0.0, 60.0), v(j, BAR_R, 60.0), v(j + 1, BAR_R, 60.0)));
    }
    t
}

/// The bar's skin over stations 24..36, within 0.4 rad of the +z side.
fn patch() -> Vec<Triangle> {
    bar()
        .into_iter()
        .filter(|t| {
            let g = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
            g.x > 24.0 && g.x < 36.0 && g.y.hypot(g.z) > 9.0 && g.y.atan2(g.z).abs() < 0.4
        })
        .collect()
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(2.5),
        tool_diameter: 2.0 * R,
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: 30.0,
        retract_z: None,
        top_z: 10.2,
        bottom_z: -10.2,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The spec with the real cutter (a 6 mm ball, 30 mm of flutes, a 6 mm
/// shank) at `clearance`.
fn spec(tris: Vec<Triangle>, clearance: f64) -> AvoidSpec {
    let g = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 30.0, shank_radius: R, shank_len: 30.0, holder_radius: 10.0, holder_len: 20.0 };
    let items = if tris.is_empty() { Vec::new() } else { vec![AvoidItem { label: "patch".into(), tris, edges: Vec::new() }] };
    AvoidSpec { items, cutter: Cutter { corner_r: R, ..Cutter::flat(&g) }, clearance }
}

fn plan(avoid: Option<&AvoidSpec>, s: f64) -> Toolpath {
    let facets = bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    rotary_parallel_leave_avoiding(&facets, None, None, ax, &finish(), &AxisControl::default(), RadialHeights::default(), (s, avoid))
        .expect("the bar takes passes")
}

/// The real ball's centre at a move's end.
fn centre(m: &Move) -> Option<Point3> {
    m.axis.map(|a| Point3::new(m.to.x + a[0] * R, m.to.y + a[1] * R, m.to.z + a[2] * R))
}

/// The nearest each move's swept ball centre comes to `tris`, with the
/// move's kind and its end centre.
fn gaps(path: &Toolpath, tris: &[Triangle]) -> Vec<(MoveKind, Point3, f64)> {
    let mut prev = None;
    let mut out = Vec::new();
    for m in &path.moves {
        let c = centre(m);
        if let (Some(a), Some(b)) = (prev, c) {
            out.push((m.kind, b, tris.iter().map(|t| dist_seg_tri(a, b, t)).fold(f64::INFINITY, f64::min)));
        }
        prev = c.or(prev);
    }
    out
}

fn low(g: &[(MoveKind, Point3, f64)]) -> f64 {
    g.iter().map(|g| g.2).fold(f64::INFINITY, f64::min)
}

#[test]
fn the_real_tool_keeps_the_clearance_and_the_cut_stops_no_further_out() {
    let tris = patch();
    assert!(!tris.is_empty(), "the patch has facets");
    let sp = spec(tris.clone(), CLEAR + S);
    let plain = plan(None, S);
    assert!(low(&gaps(&plain, &tris)) < R + CLEAR + S, "the plain passes come near the patch");
    let path = plan(Some(&sp), S);
    let near = gaps(&path, &tris);
    assert!(low(&near) >= R + CLEAR + S, "a swept ball centre stands {:.4} mm from the patch, inside {R} + {CLEAR} + {S}", low(&near));
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full real tool keeps the clearance with the allowance: {hits:?}");
    // The allowance is counted once: the nearest cut stands at the reach
    // (pad and one sample step over it), not `S` further out.
    let cut: Vec<&(MoveKind, Point3, f64)> = near.iter().filter(|g| g.0 == MoveKind::Feed).collect();
    let nearest = cut.iter().map(|g| g.2).fold(f64::INFINITY, f64::min);
    assert!(nearest < R + CLEAR + S + 0.3, "the nearest cut centre stands {nearest:.4} mm off, stopped short of the reach");
    // The passes over the patch cut on both sides of it, never over it.
    let over: Vec<&Point3> = cut.iter().map(|g| &g.1).filter(|c| c.y.atan2(c.z).abs() < 0.2).collect();
    assert!(over.iter().any(|c| c.x < 20.0) && over.iter().any(|c| c.x > 40.0), "the pass cuts before the patch and after it");
    assert!(!over.iter().any(|c| c.x > 25.0 && c.x < 35.0), "nothing is cut over the patch");
    // The bar keeps its allowance, less the raster's chord budget.
    let off = low(&gaps(&path, &bar()).into_iter().filter(|g| g.0 != MoveKind::Rapid).collect::<Vec<_>>());
    assert!(off >= R + S - finish().tolerance, "the swept ball comes {:.4} mm off the bar, inside the allowance", off - R);
    // The notes state the user's clearance and the allowance.
    let says = |what: &str| path.notes.iter().any(|n| n.contains(what));
    assert!(says("stop before 'Do not touch' patch (clearance 0.500 mm) and go on after it"), "{:?}", path.notes);
    assert!(says("1.000 mm stock to leave"), "{:?}", path.notes);
}

#[test]
fn zero_is_the_keep_out_entry_and_nothing_protected_is_the_leave_entry() {
    let facets = bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    let (p, c, radial) = (finish(), AxisControl::default(), RadialHeights::default());
    let sp = spec(patch(), CLEAR);
    let kept = rotary_parallel_over_stated_avoiding(&facets, None, None, ax, &p, &c, radial, Some(&sp)).expect("the kept program");
    assert!(kept.notes.iter().any(|n| n.contains("stop before 'Do not touch' patch")), "{:?}", kept.notes);
    assert_eq!(plan(Some(&sp), 0.0), kept, "0 is the keep-out entry, moves and notes");
    // Nothing protected: the grown-ball plan laid down, as #7409 writes
    // it (a stated stepover keeps the tolerance; no band is stated).
    let q = Finish3DParams { tool_diameter: p.tool_diameter + 2.0 * S, ..p };
    let mut laid = rotary_parallel_over_stated(&facets, None, None, ax, &q, &c, radial).expect("the grown-ball plan");
    lay_down("Rotary Parallel", &mut laid, S).expect("the tips lay down");
    laid.notes.push(leave_note("Rotary Parallel", S));
    assert_eq!(plan(None, S), laid, "no list is the leave entry");
    assert_eq!(plan(Some(&spec(Vec::new(), CLEAR + S)), S), laid, "an empty list too");
}
