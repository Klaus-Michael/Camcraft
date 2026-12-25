//! #8208: the chord of a step is held at its own middle, not only at the
//! curve's. The surfaces here are formulas, so each expected height is
//! exact and no mesh, support query or program check has a say in it.
//!
//! Gate map (#8208): covers camcraft_motion::finishing3d (march, march_chord,
//! shadow::march_loop).
//! Provenance: the issue's reading (#8208) and the geometry of a chord; no
//! vendor material.

use std::cell::Cell;
use std::f64::consts::TAU;

use super::march::{march_curve, march_curve_blind};
use super::march_chord::off;
use super::shadow::march_loop;
use crate::geo2d::Point2;

/// The report's march: a 3.175 mm ball at tolerance 0.05.
const DELTA0: f64 = 0.5635;
const TOL: f64 = 0.05;
const EPS: f64 = 0.005;

/// A round hill of slope 0.6 about the origin.
fn hill(q: Point2) -> f64 {
    10.0 - 0.6 * q.x.hypot(q.y)
}

/// How far the deepest chord middle of `runs` is below `ground`, mm.
fn deepest(runs: &[Vec<(Point2, f64)>], ground: impl Fn(Point2) -> f64) -> f64 {
    let mid = |a: Point2, b: Point2| Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    runs.iter()
        .flat_map(|r| r.windows(2))
        .map(|w| ground(mid(w[0].0, w[1].0)) - (w[0].1 + w[1].1) * 0.5)
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Red before #8208: 0.024 mm. The loop keeps one height around the hill,
/// so its middle agrees with its ends at every step; the chord does not.
#[test]
fn a_loop_around_a_hill_does_not_cut_through_its_side() {
    let ring: Vec<Point2> = (0..256).map(|i| TAU * f64::from(i) / 256.0).map(|a| Point2::new(a.cos(), a.sin())).collect();
    let runs = march_loop(&ring, &|q| Some(hill(q)), DELTA0, TOL, EPS, 0.0);
    assert_eq!(runs.len(), 1, "one closed run");
    let deep = deepest(&runs, hill);
    assert!(deep <= EPS + 1e-6, "a chord passes {deep:.4} mm below the hill");
    assert!(runs[0].len() < 60, "and the refinement stops at the budget: {} points", runs[0].len());
}

/// Red before #8208: the same law on a curve with its own parameter, on
/// both doors of the march (the spirals ride the blind one).
#[test]
fn a_turn_around_a_hill_does_not_cut_through_its_side() {
    let pos = |a: f64| Point2::new(1.2 * a.cos(), 1.2 * a.sin());
    let dist = |a: f64, b: f64| 2.4 * ((b - a) * 0.5).sin().abs();
    let (unit, sup) = (|_: f64| 1.0 / 1.2, |q: Point2| Some(hill(q)));
    for runs in [
        march_curve(0.0, TAU, &pos, &dist, &unit, &sup, DELTA0, TOL, EPS, 0.0),
        march_curve_blind(0.0, TAU, &pos, &dist, &unit, &sup, DELTA0, TOL, EPS, 0.0),
    ] {
        let deep = deepest(&runs, hill);
        assert!(deep <= EPS + 1e-6, "a chord passes {deep:.4} mm below the hill");
    }
}

/// Red before #8208. The ground ends inside radius 1, and the loop at 1.004
/// rides beside the hole: a chord whose middle is over the hole is refused.
#[test]
fn a_chord_over_missing_ground_is_refused() {
    let ring: Vec<Point2> =
        (0..720).map(|i| TAU * f64::from(i) / 720.0).map(|a| Point2::new(1.004 * a.cos(), 1.004 * a.sin())).collect();
    let sup = |q: Point2| (q.x.hypot(q.y) >= 1.0).then_some(3.0);
    let runs = march_loop(&ring, &sup, DELTA0, TOL, EPS, 0.0);
    assert_eq!(runs.len(), 1);
    for w in runs[0].windows(2) {
        let mid = Point2::new((w[0].0.x + w[1].0.x) * 0.5, (w[0].0.y + w[1].0.y) * 0.5);
        assert!(sup(mid).is_some(), "the chord {:?} -> {:?} passes over the hole", w[0].0, w[1].0);
    }
}

/// The curve's own middle is still held: a ridge under it that the chord
/// passes beside is refused as before.
#[test]
fn a_ridge_under_the_curve_alone_is_still_refused() {
    let (a, m, b) = (Point2::new(-0.25, 0.0), Point2::new(0.0, 0.04), Point2::new(0.25, 0.0));
    let ridge = |q: Point2| Some(if q.y > 0.02 { 0.1 } else { 0.0 });
    assert!(off(a, m, b, 0.0, EPS, &ridge) > EPS);
}

/// The user's minimum step stays the floor of this refinement too.
#[test]
fn the_minimum_step_floors_the_refinement() {
    let ring: Vec<Point2> = (0..256).map(|i| TAU * f64::from(i) / 256.0).map(|a| Point2::new(a.cos(), a.sin())).collect();
    let runs = march_loop(&ring, &|q| Some(hill(q)), DELTA0, TOL, 1e-6, 0.4);
    let n = runs[0].len();
    // The last chord is what is left of the loop.
    for w in runs[0][..n - 1].windows(2) {
        let d = (w[1].0.x - w[0].0.x).hypot(w[1].0.y - w[0].0.y);
        assert!(d > 0.39, "a chord of {d:.4} mm under a floor of 0.4");
    }
}

/// A line keeps every move: the step test asks one question on it, the
/// one it asked before #8208, and gives that answer. Lines at 360 angles,
/// near the origin and a metre from it, at every step length of the march.
#[test]
fn a_straight_line_is_asked_what_it_was_asked_before() {
    let ripple = |q: Point2| (q.x * 1.7).sin() * 0.4 + (q.y * 0.9).cos() * 0.3;
    for origin in [Point2::new(0.0, 0.0), Point2::new(1000.125, -987.375)] {
        for k in 0..360 {
            let (s, c) = (f64::from(k) * TAU / 360.0).sin_cos();
            let pos = |t: f64| Point2::new(origin.x + t * c, origin.y + t * s);
            for h in 0..12 {
                let (t, tn) = (f64::from(k) * 0.37, f64::from(k) * 0.37 + DELTA0 / f64::from(1 << h));
                let asked = Cell::new(0);
                let ask = |q: Point2| {
                    asked.set(asked.get() + 1);
                    Some(ripple(q))
                };
                let m = pos((t + tn) * 0.5);
                let z = (ripple(pos(t)) + ripple(pos(tn))) * 0.5;
                let dev = off(pos(t), m, pos(tn), z, EPS, &ask);
                assert_eq!((asked.get(), dev), (1, (ripple(m) - z).abs()), "angle {k}, halving {h}");
            }
        }
    }
}
