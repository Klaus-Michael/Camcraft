//! #7409: the radial stock to leave's tip law (`multiaxis::lay_down`)
//! and its door (`check_leave`). A grown-ball program moves each tip
//! back along its own pose by the allowance, so the real ball stands on
//! the planned centre; an arc moves whole or is refused, and a broken
//! chain is refused, never bent. Rotary Parallel's leave on a laid
//! stepped bar (a shoulder cone, whose normal is off the radial): 0 is
//! the kind itself, and a stated allowance keeps every swept ball
//! centre `r + s` off the mesh, less the raster's chord budget. The
//! wrap passes (#7175) on an elliptical bar: 0 is `rotary_parallel_wrap`
//! itself, the two called in one run and compared whole.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_sim::stock_sim::dist_seg_tri;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{
    axis, check_leave, lay_down, rotary_parallel_leave, rotary_parallel_over_stated, rotary_parallel_wrap,
    rotary_parallel_wrap_leave, AxisControl, RadialHeights,
};

fn posed(kind: MoveKind, from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    let mut m = Move::new(kind, from, to, (kind != MoveKind::Rapid).then_some(500.0));
    m.axis = axis;
    m
}

const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

#[test]
fn each_tip_moves_along_its_own_pose_and_the_chain_stays_whole() {
    let (a, b, c) = (Point3::new(0.0, 0.0, 9.0), Point3::new(1.0, 0.0, 6.0), Point3::new(2.0, 6.0, 0.0));
    let mut t = Toolpath::new(vec![
        posed(MoveKind::Rapid, a, a, Some(Z)),
        posed(MoveKind::Feed, a, b, Some(Z)),
        posed(MoveKind::Feed, b, c, Some(Y)),
        // No pose: the upright reading, as `retip::tip_of` places it.
        posed(MoveKind::Feed, c, a, None),
    ]);
    lay_down("Rotary Flow", &mut t, 0.5).expect("a whole chain lays down");
    let m = &t.moves;
    assert_eq!(m[1].to, Point3::new(1.0, 0.0, 6.5));
    assert_eq!(m[2].from, m[1].to, "a start is the end before it");
    assert_eq!(m[2].to, Point3::new(2.0, 6.5, 0.0));
    assert_eq!(m[3].to, Point3::new(0.0, 0.0, 9.5));
    assert_eq!(m[0].from, Point3::new(0.0, 0.0, 9.5), "the first start moves on its own pose");
    assert!(m.windows(2).all(|w| w[1].from == w[0].to));
}

#[test]
fn an_arc_moves_whole_where_its_pose_holds() {
    let (a, b) = (Point3::new(1.0, 0.0, 4.0), Point3::new(0.0, 1.0, 4.0));
    let mut arc = posed(MoveKind::Feed, a, b, Some(Z));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xz });
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, a, Some(Z)), arc]);
    lay_down("Rotary Flow", &mut t, 0.25).expect("a held pose keeps the arc");
    // XZ stores the centre as (x, z): the shift's z rides it.
    let got = t.moves[1].arc.expect("still an arc").center;
    assert_eq!((got.x, got.y), (0.0, 0.25));
    assert_eq!(t.moves[1].to, Point3::new(0.0, 1.0, 4.25));
}

#[test]
fn an_arc_whose_pose_turns_is_refused_by_name() {
    let (a, b) = (Point3::new(1.0, 0.0, 4.0), Point3::new(0.0, 1.0, 4.0));
    let mut arc = posed(MoveKind::Feed, a, b, Some(Y));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, a, Some(Z)), arc]);
    let e = lay_down("Rotary Guided", &mut t, 0.25).expect_err("a turning arc cannot move whole");
    assert!(e.to_string().contains("Rotary Guided: move 1 is an arc whose pose turns"), "{e}");
}

#[test]
fn a_broken_chain_is_refused_by_name() {
    let (a, b) = (Point3::new(0.0, 0.0, 9.0), Point3::new(1.0, 0.0, 6.0));
    let mut t = Toolpath::new(vec![posed(MoveKind::Feed, a, b, Some(Z)), posed(MoveKind::Feed, a, b, Some(Z))]);
    let e = lay_down("Rotary Parallel", &mut t, 0.25).expect_err("a gap has no tip to follow");
    assert!(e.to_string().contains("move 1 does not start where move 0 ends"), "{e}");
}

#[test]
fn the_door_takes_zero_and_more_and_refuses_the_rest() {
    assert!(check_leave("Rotary Flow", 0.0).is_ok());
    assert!(check_leave("Rotary Flow", 0.3).is_ok());
    for bad in [-0.01, f64::NAN, f64::INFINITY] {
        let Err(GenError::Invalid(m)) = check_leave("Rotary Flow", bad) else {
            panic!("{bad} must be refused");
        };
        assert!(m.starts_with("Rotary Flow: the stock to leave must be 0 or more mm"), "{m}");
    }
    let Err(GenError::Invalid(m)) = check_leave("Rotary Guided", 1e308) else {
        panic!("an allowance no ball can grow by must be refused");
    };
    assert!(m.contains("Rotary Guided: the stock to leave 1e308 mm is too large"), "{m}");
}

/// A bar laid on +x, revolved from `(rho, x)` stations: a d4 foot, a
/// shoulder cone down to d2.4, a d2.4 neck.
fn stepped_bar() -> Vec<Triangle> {
    let meridian = [(0.0, 0.0), (2.0, 0.0), (2.0, 6.0), (1.2, 8.5), (1.2, 18.0), (0.0, 18.0)];
    let n = 48usize;
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (v(j, ra, xa), v(j + 1, ra, xa), v(j, rb, xb), v(j + 1, rb, xb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 10.0,
        retract_z: None,
        top_z: 3.0,
        bottom_z: -3.0,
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

fn parallel(s: Option<f64>) -> Toolpath {
    let facets = stepped_bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    let (p, c) = (finish(), AxisControl::default());
    match s {
        None => rotary_parallel_over_stated(&facets, None, None, ax, &p, &c, RadialHeights::default()),
        Some(s) => rotary_parallel_leave(&facets, None, None, ax, &p, &c, RadialHeights::default(), s),
    }
    .expect("the laid bar takes passes")
}

#[test]
fn zero_is_rotary_parallel_itself() {
    assert_eq!(parallel(Some(0.0)), parallel(None));
}

/// The nearest each cut move's swept ball centre comes to the mesh.
fn parallel_gaps(path: &Toolpath, facets: &[Triangle], r: f64) -> Vec<f64> {
    let centre = |m: &Move| m.axis.map(|a| Point3::new(m.to.x + a[0] * r, m.to.y + a[1] * r, m.to.z + a[2] * r));
    let mut prev = None;
    let mut gaps = Vec::new();
    for m in &path.moves {
        let c = centre(m);
        if let (Some(a), Some(b), true) = (prev, c, m.kind != MoveKind::Rapid) {
            gaps.push(facets.iter().map(|t| dist_seg_tri(a, b, t)).fold(f64::INFINITY, f64::min));
        }
        prev = c.or(prev);
    }
    gaps
}

#[test]
fn rotary_parallel_keeps_the_allowance_over_the_shoulder() {
    let (facets, r, s) = (stepped_bar(), 1.0, 0.3);
    let min = |g: &[f64]| g.iter().copied().fold(f64::INFINITY, f64::min);
    // The kernel's own floor: the raster's drop rides the facets within
    // its budget, so the bare ball may dip a few microns past r.
    let bare = min(&parallel_gaps(&parallel(None), &facets, r));
    let gaps = parallel_gaps(&parallel(Some(s)), &facets, r);
    let low = min(&gaps);
    assert!(low >= r + s - finish().tolerance, "the swept ball comes {:.4} mm off the bar, inside the allowance", low - r);
    assert!(low - s >= bare - 1e-3, "the allowance adds its whole {s} mm to the kernel's floor: {:.4} vs {:.4}", low - r, bare - r);
    let on = gaps.iter().filter(|g| **g <= r + s + 0.05).count();
    assert!(gaps.len() > 20 && on * 2 > gaps.len(), "{on} of {} cut moves ride the offset skin", gaps.len());
}

/// #7409 review: the pass spacing is the real ball's. A stated stepover
/// past the real diameter leaves uncut ground under it, however wide the
/// grown ball - refused as at 0; one inside it plans.
#[test]
fn a_stepover_past_the_real_ball_is_refused_whatever_the_allowance() {
    let facets = stepped_bar();
    let ax = axis::fit(&facets).expect("the laid bar's axis");
    let c = AxisControl::default();
    let wide = Finish3DParams { stepover: Some(2.2), ..finish() };
    for s in [0.0, 0.3] {
        let e = rotary_parallel_leave(&facets, None, None, ax, &wide, &c, RadialHeights::default(), s)
            .expect_err("a 2.2 mm stepover under a 2 mm ball leaves uncut ground");
        assert!(e.to_string().contains("stepover 2.2 mm reaches the scallop ceiling"), "{s}: {e}");
    }
    let fine = Finish3DParams { stepover: Some(1.6), ..finish() };
    rotary_parallel_leave(&facets, None, None, ax, &fine, &c, RadialHeights::default(), 0.3).expect("inside the real ball");
}

/// A closed prism along +x from `x0` to `x1` over the cross-section
/// `ring` (y, z), counter-clockwise and star-shaped from the axis.
fn prism(ring: &[(f64, f64)], x0: f64, x1: f64) -> Vec<Triangle> {
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::new();
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        t.push(Triangle::new(p(x0, a), p(x0, b), p(x1, b)));
        t.push(Triangle::new(p(x0, a), p(x1, b), p(x1, a)));
        t.push(Triangle::new(p(x0, (0.0, 0.0)), p(x0, b), p(x0, a)));
        t.push(Triangle::new(p(x1, (0.0, 0.0)), p(x1, a), p(x1, b)));
    }
    t
}

/// The review's keyed bar: a round bar R 10 along x from 0 to 60, with a
/// keyway in its +y side over stations 20..40 (walls at z = +-5, floor
/// at y = 6).
fn keyed_bar() -> Vec<Triangle> {
    let arc = |n: usize, from: f64, to: f64| -> Vec<(f64, f64)> {
        (0..=n).map(|j| from + (to - from) * j as f64 / n as f64).map(|th| (10.0 * th.cos(), 10.0 * th.sin())).collect()
    };
    let tau = std::f64::consts::TAU;
    let a = (0.5f64).asin();
    let round = &arc(64, 0.0, tau)[..64];
    let mut key = arc(60, a, tau - a);
    key.extend([(6.0, -5.0), (6.0, 5.0)]);
    let mut t = prism(round, 0.0, 20.0);
    t.extend(prism(&key, 20.0, 40.0));
    t.extend(prism(round, 40.0, 60.0));
    t
}

/// Every cut tip's radius as the band trim reads it - its ball centre's
/// radius about the axis less the real radius `r` - lowest and highest.
fn cut_radii(path: &Toolpath, ax: &axis::Axis, r: f64) -> (f64, f64) {
    let l = ax.dir.dot(ax.dir).sqrt();
    let d = Point3::new(ax.dir.x / l, ax.dir.y / l, ax.dir.z / l);
    let mut span = (f64::INFINITY, f64::NEG_INFINITY);
    let ms = &path.moves;
    // The cut: a Feed with no Rapid beside it (the relink's lifts lead
    // to a Rapid; its ramped infeeds come from one).
    let rapid = |i: Option<usize>| i.and_then(|i| ms.get(i)).is_some_and(|m| m.kind == MoveKind::Rapid);
    for (_, m) in ms.iter().enumerate().filter(|(i, m)| m.kind == MoveKind::Feed && !rapid(i.checked_sub(1)) && !rapid(Some(i + 1))) {
        let a = m.axis.unwrap_or(Z);
        for tip in [m.from, m.to] {
            let v = Point3::new(tip.x + a[0] * r, tip.y + a[1] * r, tip.z + a[2] * r) - ax.origin;
            let k = v.dot(d);
            let w = Point3::new(v.x - d.x * k, v.y - d.y * k, v.z - d.z * k);
            let rho = w.dot(w).sqrt() - r;
            span = (span.0.min(rho), span.1.max(rho));
        }
    }
    span
}

/// #7409 review: a stated radial band holds the REAL cut. The trim reads
/// the grown tip, so it is handed the band `s` lower; the emitted tips
/// then stay inside 6.5..9.8 with the allowance as at 0.
#[test]
fn a_stated_band_holds_the_real_cut_with_the_allowance() {
    let facets = keyed_bar();
    let ax = axis::fit(&facets).expect("the keyed bar's axis");
    let p = Finish3DParams { tool_diameter: 6.0, tolerance: 0.1, stepover: Some(1.5), clearance_z: 25.0, top_z: 10.2, bottom_z: -10.2, ..finish() };
    let band = RadialHeights { clearance: Some(25.0), retract: None, top: Some(9.8), bottom: Some(6.5) };
    for s in [0.0, 0.5] {
        let path = rotary_parallel_leave(&facets, None, None, ax, &p, &AxisControl::default(), band, s).expect("the band cuts");
        let (lo, hi) = cut_radii(&path, &ax, 3.0);
        // The trim's own edge read rides the chord budget (a quarter of the
        // tolerance): 6.4955 at 0 too.
        assert!(lo >= 6.5 - 0.025 && hi <= 9.8 + 0.025, "{s}: the cut tips span {lo:.4}..{hi:.4}, outside the band 6.5..9.8");
    }
}

/// An elliptical bar 12 x 8 along x from 0 to 32 on the line x: no
/// shape of revolution about it, so the wrap passes (#7175).
fn elliptical_bar() -> Vec<Triangle> {
    let ring: Vec<(f64, f64)> =
        (0..64).map(|j| std::f64::consts::TAU * f64::from(j) / 64.0).map(|th| (12.0 * th.cos(), 8.0 * th.sin())).collect();
    prism(&ring, 0.0, 32.0)
}

/// The wrap passes over the elliptical bar with the BN-0600 at the
/// kind's default stepover: `None` calls `rotary_parallel_wrap` direct,
/// `Some(s)` the stock-to-leave entry the generator calls.
fn wrap(s: Option<f64>) -> Toolpath {
    let facets = elliptical_bar();
    let ax = axis::Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let tool = camcraft_motion::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let p = Finish3DParams { tool_diameter: tool.diameter, clearance_z: 20.0, ..finish() };
    let (c, band) = (AxisControl::default(), RadialHeights::default());
    match s {
        None => rotary_parallel_wrap(&facets, None, &ax, &tool, &p, &c, band),
        Some(s) => rotary_parallel_wrap_leave(&facets, None, &ax, &tool, &p, &c, band, (s, None)),
    }
    .expect("the elliptical bar takes the wrap passes")
}

/// The audit of #7328: the pin compares the two programs of one run,
/// every move, pose, feed and note, so it holds on every host.
#[test]
fn zero_is_the_wrap_passes_themselves() {
    let (direct, at_zero) = (wrap(None), wrap(Some(0.0)));
    assert!(direct.moves.len() > 100, "only {} moves", direct.moves.len());
    assert!(direct.notes.iter().any(|n| n.contains("not a shape of revolution")), "the wrap passes: {:?}", direct.notes);
    assert!(
        at_zero == direct,
        "0 must be rotary_parallel_wrap itself: {} vs {} moves, notes {:?} vs {:?}",
        at_zero.moves.len(),
        direct.moves.len(),
        at_zero.notes,
        direct.notes
    );
}
