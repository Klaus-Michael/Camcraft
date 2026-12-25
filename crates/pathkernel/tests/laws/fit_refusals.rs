//! #4895 step a7, law `arc_fit` (the refusals and the bounds): each refusal of the fit stage
//! (`docs/design/path-kernel-k0-rev3.md` 4.6 and 8.1, `docs/decisions/4895-a7-fit-round-runs.md`)
//! is forced by name, with its stage and its place; each bound is sharp. An exact arc stays one
//! arc; an arc of more than a half turn is cut at the half turn; the arc count bound holds at 1024
//! and refuses at 1025; chords that leave their arc by more than 0.005 are refused; a run that is
//! smooth but would get arcs that meet at a corner is refused; a straight part of a round run is
//! refused as a line move; a point or depth off the arc is within 0.005 in the fit, or the run is
//! refused. No refusal text holds a number that is not finite.

use super::arc_fit::{fit_checked, fit_error, flat};
use super::boundary_field::p;
use camcraft_pathkernel::fit::{BAD_FIT_INPUT, FIT_CHORD, FIT_NOT_REACHED, FIT_TOL, MAX_ARC_SWEEP, MAX_FIT_ARCS, fit_round};
use camcraft_pathkernel::{Point2, Refusal, Stage};
use std::f64::consts::FRAC_PI_2;

/// The points of the circle about `c` of radius `r` from the angle `a0` (deg), `n` steps of `step`
/// (deg); negative steps run clockwise.
fn arc_pts(c: Point2, r: f64, a0: f64, step: f64, n: usize) -> Vec<Point2> {
    (0..=n).map(|k| (a0 + step * k as f64).to_radians()).map(|a| p(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

fn refused(pts: &[(Point2, f64)]) -> Refusal {
    let r = fit_round(pts).expect_err("refused");
    assert_eq!(r.stage(), Stage::Fit, "{r:?}");
    for bad in ["NaN", "inf"] {
        assert!(!r.reason().contains(bad) && !r.fix_text().unwrap_or("").contains(bad), "{r:?}");
    }
    r
}

/// Alternating half circles of radius 1 along the X axis, 36 chords of 5 deg each.
fn waves(n: usize) -> Vec<Point2> {
    let mut out = vec![p(0.0, 0.0)];
    for k in 0..n {
        let c = p(2.0 * k as f64 + 1.0, 0.0);
        let (a0, step) = if k % 2 == 0 { (180.0, -5.0) } else { (180.0, 5.0) };
        out.extend(arc_pts(c, 1.0, a0, step, 36).into_iter().skip(1));
    }
    out
}

#[test]
fn arc_fit_an_exact_arc_stays_one_arc() {
    let arcs = fit_checked(&flat(&arc_pts(p(3.0, -2.0), 10.0, 20.0, 0.5, 180)));
    assert_eq!(arcs.len(), 1, "{arcs:?}");
    let a = arcs[0];
    assert!((a.centre().x - 3.0).abs() <= 1e-9 && (a.centre().y + 2.0).abs() <= 1e-9 && (a.radius() - 10.0).abs() <= 1e-9, "{a:?}");
    assert!((a.sweep() - FRAC_PI_2).abs() <= 1e-9, "{a:?}");
    // Clockwise: one G2 arc.
    let cw = fit_checked(&flat(&arc_pts(p(0.0, 0.0), 4.0, 90.0, -1.0, 120)));
    assert!(cw.len() == 1 && !cw[0].ccw(), "{cw:?}");
}

#[test]
fn arc_fit_an_arc_above_a_half_turn_is_cut_at_most_at_the_half_turn() {
    let arcs = fit_checked(&flat(&arc_pts(p(0.0, 0.0), 5.0, 0.0, 0.5, 540)));
    assert_eq!(arcs.len(), 2, "{arcs:?}");
    assert!((arcs[0].sweep() - MAX_ARC_SWEEP).abs() <= 1e-9, "the first arc is a half turn: {:?}", arcs[0]);
}

#[test]
fn arc_fit_the_arc_count_bound_holds_at_1024_and_refuses_at_1025() {
    // The full check of the fit runs on the first 8 waves; the count on all 1024.
    assert_eq!(fit_checked(&flat(&waves(8))).len(), 8, "one arc for each half circle");
    let at = fit_round(&flat(&waves(MAX_FIT_ARCS))).expect("1024 arcs fit");
    assert_eq!(at.out().map(Vec::len), Some(MAX_FIT_ARCS));
    let r = refused(&flat(&waves(MAX_FIT_ARCS + 1)));
    assert_eq!(r.reason(), FIT_NOT_REACHED);
    assert!(r.fix_text().is_some_and(|f| f.contains("arc count")), "{r:?}");
}

#[test]
fn arc_fit_chords_that_leave_their_arc_by_more_than_0_005_are_refused() {
    // R100 in steps of 10 deg: the points are on the circle, each chord 0.38 inside it.
    let r = refused(&flat(&arc_pts(p(0.0, 0.0), 100.0, 0.0, 10.0, 9)));
    assert_eq!(r.reason(), FIT_NOT_REACHED);
    assert!(r.place() == Some(p(100.0, 0.0)) && r.fix_text().is_some_and(|f| f.contains("finer")), "{r:?}");
    // The sharp edge: chords of 0.005 sagitta fit, chords a little more do not (the design's
    // number, not the constant: 4.6).
    assert_eq!(FIT_TOL, 0.005);
    let step = |sag: f64| (2.0 * (1.0 - sag / 10.0).acos()).to_degrees();
    fit_checked(&flat(&arc_pts(p(0.0, 0.0), 10.0, 0.0, step(0.005 * 0.999), 4)));
    assert_eq!(refused(&flat(&arc_pts(p(0.0, 0.0), 10.0, 0.0, step(0.005 * 1.001), 4))).reason(), FIT_NOT_REACHED);
}

#[test]
fn arc_fit_a_point_or_a_depth_off_the_arc_stays_within_0_005() {
    // One point 0.006 out of an arc of R10 in 0.5 deg steps.
    let mut pts = flat(&arc_pts(p(0.0, 0.0), 10.0, 0.0, 0.5, 120));
    pts[60].0 = p(pts[60].0.x * 1.0006, pts[60].0.y * 1.0006);
    match fit_round(&pts) {
        Ok(v) => assert!(fit_error(&pts, v.out().unwrap()) <= FIT_TOL, "the fit error"),
        Err(r) => assert_eq!(r.stage(), Stage::Fit),
    }
    // A rise that is not linear in the sweep (z = t^2, 0 to 1): the arcs follow it within 0.005.
    let xy = arc_pts(p(0.0, 0.0), 10.0, 0.0, 0.5, 180);
    let n = xy.len() - 1;
    let pts: Vec<(Point2, f64)> = xy.iter().enumerate().map(|(k, q)| (*q, (k as f64 / n as f64).powi(2))).collect();
    let arcs = fit_checked(&pts);
    assert!(arcs.len() > 1, "a rise not linear in the sweep is not one arc");
}

#[test]
fn arc_fit_a_smooth_run_whose_arcs_would_meet_at_a_corner_is_refused() {
    // p1, p2, p3 in one line (the run turns 0 at p2); the arcs through p0-p1-p2 and p2-p3-p4 break
    // by 16 deg there, and no single arc holds the five points.
    let pts = flat(&[p(-0.2, -0.03), p(-0.1, 0.0), p(0.0, 0.0), p(0.1, 0.0), p(0.2, -0.03)]);
    let r = refused(&pts);
    assert_eq!(r.reason(), FIT_NOT_REACHED);
    assert!(r.place() == Some(p(0.0, 0.0)) && r.fix_text().is_some_and(|f| f.contains("corner")), "{r:?}");
}

#[test]
fn arc_fit_the_step_back_arc_meets_the_arc_before_it_within_a_degree_or_the_run_is_refused() {
    // Review of #7582: with two arcs before the step-back, the shorter arc that takes the place of the
    // arc before it has another tangent at its start, so the joint there broke by 2.67 deg on this
    // smooth run and the fit was accepted. It is refused by name (the fix text names the corner).
    let pts = flat(&[
        p(0.0, 0.0),
        p(0.29858006908252466, 0.0),
        p(0.5301319436278452, -0.011415450653146437),
        p(0.8204930177396198, -0.03394839052270192),
        p(1.1165591400102723, -0.05461052356870061),
        p(1.2722555302329637, -0.0700222042499846),
        p(1.4711229401243036, -0.08390542675488585),
        p(1.6168042651667163, -0.0940018174746022),
        p(1.7947786290231251, -0.0979342503872322),
    ]);
    let r = refused(&pts);
    assert_eq!(r.reason(), FIT_NOT_REACHED);
    assert!(r.fix_text().is_some_and(|f| f.contains("corner")), "{r:?}");
}

#[test]
fn arc_fit_a_straight_part_of_a_round_run_is_refused_as_line_moves() {
    assert_eq!(refused(&flat(&[p(0.0, 0.0), p(1.0, 0.0)])).reason(), FIT_CHORD, "one chord");
    assert_eq!(refused(&flat(&[p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0)])).reason(), FIT_CHORD, "three in a line");
    // Almost in a line: the circle has its centre 5e12 away, out of the range of 1e12.
    assert_eq!(refused(&flat(&[p(0.0, 0.0), p(1.0, 1e-13), p(2.0, 0.0)])).reason(), FIT_CHORD, "a centre out of range");
    // An arc of R5, then a straight tail of 10 points tangent to it.
    let mut run = arc_pts(p(0.0, 0.0), 5.0, -90.0, 0.5, 180);
    run.extend((1..=10).map(|k| p(5.0, f64::from(k))));
    assert_eq!(refused(&flat(&run)).reason(), FIT_CHORD, "a straight tail");
}

#[test]
fn arc_fit_bad_input_is_refused_by_name() {
    let good = flat(&arc_pts(p(0.0, 0.0), 10.0, 0.0, 0.5, 20));
    let mut cases: Vec<Vec<(Point2, f64)>> = vec![vec![], good[..1].to_vec()];
    for (k, bad) in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1.000_001e12].into_iter().enumerate() {
        let mut c = good.clone();
        match k % 3 {
            0 => c[3].0.x = bad,
            1 => c[3].0.y = bad,
            _ => c[3].1 = bad,
        }
        cases.push(c);
    }
    let mut twice = good.clone();
    twice.insert(5, twice[5]);
    cases.push(twice);
    for c in cases {
        assert_eq!(refused(&c).reason(), BAD_FIT_INPUT);
    }
}

#[test]
fn arc_fit_huge_coordinates_fit_or_refuse_with_finite_values() {
    // R1 about (1e12 - 2, -1e12 + 2): the points carry 1e-4 of rounding.
    let pts = flat(&arc_pts(p(1e12 - 2.0, -1e12 + 2.0), 1.0, 0.0, 2.0, 45));
    match fit_round(&pts) {
        Ok(v) => assert!(v.out().unwrap().iter().all(|a| a.centre().x.is_finite() && a.radius().is_finite())),
        Err(r) => assert_eq!(r.stage(), Stage::Fit),
    }
}
