//! #8118: the chord to a run's end is a step of the march like any other:
//! tested at its middle, refined to the chord budget, never across two
//! surfaces. The grounds here are formulas along one line, so each run's
//! true end and the true height at each point are known.
//! Provenance: our own regression fixtures; no vendor material consulted.

use super::march::{march_curve, march_curve_blind};
use crate::geo2d::Point2;

const DELTA: f64 = 0.5;
const TOL: f64 = 0.05;
const CHORD: f64 = 0.005;
type Run = Vec<(Point2, f64)>;

fn march_to(t1: f64, floor: f64, ground: &impl Fn(f64) -> Option<f64>) -> Vec<Run> {
    march_curve(0.0, t1, &|t| Point2::new(t, 0.0), &|a, b| (b - a).abs(), &|_| 1.0, &|q: Point2| ground(q.x), DELTA, TOL, CHORD, floor)
}

fn march(ground: &impl Fn(f64) -> Option<f64>) -> Vec<Run> {
    march_to(6.0, 0.0, ground)
}

fn xs(run: &Run) -> Vec<f64> {
    run.iter().map(|(q, _)| q.x).collect()
}

/// The deepest any chord of `run` passes under the ground, and the largest
/// deviation at the middle of a chord.
fn sag(run: &Run, ground: &impl Fn(f64) -> Option<f64>) -> (f64, f64) {
    let (mut deep, mut mid) = (0.0f64, 0.0f64);
    for w in run.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        for k in 0..=100 {
            let t = f64::from(k) / 100.0;
            let g = ground(a.x + (b.x - a.x) * t).expect("ground under a chord");
            let under = g - (ca + (cb - ca) * t);
            deep = deep.max(under);
            if k == 50 {
                mid = mid.max(under.abs());
            }
        }
    }
    (deep, mid)
}

/// Flat at 5, then a 45 degree fall from the fold at 3.15; ground ends at 3.3.
fn fold(x: f64) -> Option<f64> {
    (x <= 3.3).then(|| 5.0 - (x - 3.15).max(0.0))
}

/// Red before #8118: the chord 3.0 -> 3.3 passed 0.075 mm under the fold.
#[test]
fn a_fold_in_the_last_chord_of_a_run_is_refined_to_the_budget() {
    let runs = march(&fold);
    assert_eq!(runs.len(), 1);
    let (deep, mid) = sag(&runs[0], &fold);
    assert!(mid <= CHORD + 1e-9, "a chord's middle is {mid:.4} mm off, budget {CHORD}");
    assert!(deep <= 2.0 * CHORD, "a chord passes {deep:.4} mm under the ground");
    // The points up to the last chord, and the run's end, are where they were.
    assert_eq!(xs(&runs[0])[..7], [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0]);
    assert_eq!(runs[0].last().map(|(q, _)| q.x), Some(3.3));
}

/// The spiral's march holds its last chord too.
#[test]
fn the_blind_march_refines_the_last_chord_too() {
    let runs = march_curve_blind(
        0.0, 6.0, &|t| Point2::new(t, 0.0), &|a, b| (b - a).abs(), &|_| 1.0, &|q: Point2| fold(q.x), DELTA, TOL, CHORD, 0.0,
    );
    assert_eq!(runs.len(), 1);
    assert!(sag(&runs[0], &fold).1 <= CHORD + 1e-9);
    assert_eq!(runs[0].last().map(|(q, _)| q.x), Some(3.3));
}

/// Not this defect, pinned so that it stays so: the first chord of a run,
/// also of a run after a gap, was always tested and refined.
#[test]
fn a_fold_in_the_first_chord_of_a_run_is_refined_too() {
    let ground = |x: f64| (x <= 0.8 || (1.2..=4.2).contains(&x)).then(|| 5.0 - (x - 1.35).clamp(0.0, 1.0));
    let runs = march(&ground);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[1].first().map(|(q, _)| q.x), Some(1.2));
    assert!(sag(&runs[1], &ground).1 <= CHORD + 1e-9);
}

/// Guard: no fold in the last chord, no new point - level ground, a slope,
/// and a run that ends on a step of the march.
#[test]
fn a_run_that_ends_on_plane_ground_keeps_its_points() {
    for slope in [0.0, 0.6, -0.9] {
        let runs = march(&|x| (x <= 3.3).then_some(5.0 + slope * x));
        assert_eq!(runs.len(), 1, "slope {slope}");
        assert_eq!(xs(&runs[0]), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.3], "slope {slope}");
    }
    let whole = march_to(2.0, 0.0, &|_| Some(5.0));
    assert_eq!(whole.iter().map(xs).collect::<Vec<_>>(), [vec![0.0, 0.5, 1.0, 1.5, 2.0]]);
}

/// Guard: the search past a refined end starts where it always did, so the
/// next run starts at the gap's far edge and is not merged with the first.
#[test]
fn the_run_after_a_refined_end_starts_at_the_gaps_far_edge() {
    let ground = |x: f64| if x <= 3.3 { fold(x) } else { (x >= 3.48).then_some(4.85) };
    let runs = march(&ground);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0].last().map(|(q, _)| q.x), Some(3.3));
    assert_eq!(xs(&runs[1])[..2], [3.48, 3.98]);
}

/// A gap that the last chord stepped over ends the run there, as it does
/// under any other step; the ground past it is a run of its own.
#[test]
fn a_gap_under_the_last_chord_ends_the_run() {
    let ground = |x: f64| (x <= 3.12 || (3.18..=3.3).contains(&x)).then_some(5.0);
    let runs = march(&ground);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0].last().map(|(q, _)| q.x), Some(3.12));
    assert_eq!((runs[1][0].0.x, runs[1].last().map(|(q, _)| q.x)), (3.18, Some(3.3)));
}

/// No cut move spans two surfaces, the move to a run's end included.
#[test]
fn a_step_in_the_last_chord_breaks_the_run() {
    let ground = |x: f64| (x <= 3.3).then_some(if x < 3.15 { 5.0 } else { 4.0 });
    for run in march(&ground) {
        for w in run.windows(2) {
            assert!((w[1].1 - w[0].1).abs() <= (w[1].0.x - w[0].0.x) + TOL, "a chord spans the step: {w:?}");
        }
    }
}

/// The user's minimum step floors the refinement here as everywhere: a last
/// chord no longer than the floor is not split.
#[test]
fn the_minimum_step_floors_the_refinement_of_the_last_chord() {
    let runs = march_to(6.0, DELTA, &fold);
    assert_eq!(xs(&runs[0]), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.3]);
}
