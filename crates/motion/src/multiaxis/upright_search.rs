//! The upright-first law's least-lean search and its easing ([`super`]),
//! split from it along the search seam (the 400-line law).
//!
//! Provenance: moved verbatim from `upright_tilt.rs`; our own search.

use std::f64::consts::TAU;

use super::{pose_of, COARSE, LEAN_RATE, RATE, RES, SPOKES, UP};

/// Why a run has no poses: the station of the run that refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    /// No lean inside the cap clears this station.
    Touch(usize),
    /// The complete tool axis must turn faster than [`RATE`] degrees per
    /// mm to reach this station's pose from its predecessor's.
    Rate(usize),
}

/// The least lean over the spokes, tried from the bearing `from` round:
/// each later spoke searches only below the best so far. `ok` judges one
/// pose of the station.
pub(super) fn least_over_spokes(ok: &impl Fn([f64; 3]) -> bool, cap: f64, from: f64) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for m in 0..SPOKES {
        let b = from + m as f64 * TAU / SPOKES as f64;
        let bound = best.map_or(cap, |(t, _)| t - RES);
        if bound <= 0.0 {
            break;
        }
        if let Some(t) = least_on(b, 0.0, bound, ok) {
            best = Some((t, b));
        }
    }
    best
}

/// The least lean on bearing `b` above `from` (a lean known to touch)
/// and at most `cap` that clears, to [`RES`]: a coarse climb, then a
/// bisection between the last touch and the first clear.
pub(super) fn least_on(b: f64, from: f64, cap: f64, ok: &impl Fn([f64; 3]) -> bool) -> Option<f64> {
    let (mut lo, mut hi) = (from, (from + COARSE).min(cap));
    while !ok(pose_of(hi, b)) {
        if hi >= cap {
            return None;
        }
        (lo, hi) = (hi, (hi + COARSE).min(cap));
    }
    while hi - lo > RES {
        let mid = 0.5 * (lo + hi);
        if ok(pose_of(mid, b)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

/// Raise every lean so it falls at most [`LEAN_RATE`] per mm toward its
/// neighbours, both ways along the run.
pub(super) fn ease(s: &[f64], theta: &mut [f64]) {
    for k in 1..theta.len() {
        theta[k] = theta[k].max(theta[k - 1] - LEAN_RATE * (s[k] - s[k - 1]));
    }
    for k in (1..theta.len()).rev() {
        theta[k - 1] = theta[k - 1].max(theta[k] - LEAN_RATE * (s[k] - s[k - 1]));
    }
}

/// The first station whose complete tool axis (the lean and the bearing
/// together) turns from its predecessor's by more than [`RATE`] degrees
/// per mm of `s`. A turn that cannot be measured counts as too fast.
pub(super) fn too_fast(s: &[f64], theta: &[f64], bearing: &[f64]) -> Option<usize> {
    let axis = |k: usize| if theta[k] > 0.0 { pose_of(theta[k], bearing[k]) } else { UP };
    (1..theta.len()).find(|&k| {
        let (a, b) = (axis(k - 1), axis(k));
        let turn = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees();
        let allowed = RATE * (s[k] - s[k - 1]) + 1e-6;
        turn.is_nan() || turn > allowed
    })
}

/// Carry the nearest defined bearing into the stations with none.
pub(super) fn fill_gaps(b: &mut [f64]) {
    let mut last = f64::NAN;
    for x in b.iter_mut() {
        if x.is_nan() {
            *x = last;
        } else {
            last = *x;
        }
    }
    let mut next = f64::NAN;
    for x in b.iter_mut().rev() {
        if x.is_nan() {
            *x = next;
        } else {
            next = *x;
        }
    }
}
