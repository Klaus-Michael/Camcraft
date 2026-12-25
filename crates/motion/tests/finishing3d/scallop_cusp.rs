//! #5907: the cusp that the auto stepover leaves, measured with the exact
//! law. `scallop_stepover` is the small-cusp form `s = √(8·r·tol)`; the
//! exact cusp of two ball passes `s` apart on a flat floor is
//! `h = r − √(r² − s²/4)`, which is above `tol` for every `tol > 0`.
//! The form is kept on purpose (docs/decisions/5907-scallop-cusp-doc.md):
//! this file pins how far above `tol` it runs, so the doc comment and the
//! number cannot drift apart, and it reddens when the law is changed.
//!
//! Provenance: ball-end scallop height of adjacent passes (machining
//! handbooks, circle geometry); our own numbers, per the Clean-Room
//! Protocol.
//!
//! Gate map (M4.4): covers camcraft_motion::finishing3d (spacing law).

use camcraft_motion::finishing3d::{scallop_stepdown, scallop_stepover};

/// The exact cusp of two balls of radius `r` whose centres are `s` apart
/// over a flat floor.
fn exact_cusp(r: f64, s: f64) -> f64 {
    r - (r * r - s * s / 4.0).sqrt()
}

/// The stepover that leaves a cusp of exactly `tol` (`tol < r`).
fn exact_stepover(r: f64, tol: f64) -> f64 {
    2.0 * (tol * (2.0 * r - tol)).sqrt()
}

/// `tol / r` and the cusp the auto stepover leaves, in units of `tol`:
/// `(1 − √(1 − 2x)) / x` at `x = tol / r`, the numbers of the doc comment.
const READINGS: [(f64, f64); 3] = [
    (0.01, 1.005_050_634),
    (0.1, 1.055_728_090),
    (0.25, 1.171_572_875),
];

#[test]
fn the_auto_stepover_leaves_the_documented_cusp_above_tol() {
    for r in [0.5, 1.0, 3.0, 6.0] {
        for (ratio, factor) in READINGS {
            let tol = ratio * r;
            let s = scallop_stepover(r, tol);
            let h = exact_cusp(r, s);
            assert!(
                h > tol,
                "r {r} tol/r {ratio}: the small-cusp form leaves {h}, not above tol {tol}"
            );
            assert!(
                (h / tol - factor).abs() <= 1e-8,
                "r {r} tol/r {ratio}: cusp {}·tol, documented {factor}·tol",
                h / tol
            );
        }
    }
}

#[test]
fn the_auto_stepover_is_wider_than_the_exact_law_by_the_small_cusp_gap() {
    for r in [0.5, 1.0, 3.0, 6.0] {
        for (ratio, _) in READINGS {
            let tol = ratio * r;
            let exact = exact_stepover(r, tol);
            // The exact law closes the cusp at tol to the last bits.
            assert!(
                (exact_cusp(r, exact) - tol).abs() <= 1e-9 * r,
                "r {r} tol/r {ratio}: exact law leaves {}",
                exact_cusp(r, exact)
            );
            // The small-cusp form is wider by `1/√(1 − x/2)`.
            let want = 1.0 / (1.0 - ratio / 2.0).sqrt();
            let got = scallop_stepover(r, tol) / exact;
            assert!(
                (got - want).abs() <= 1e-12,
                "r {r} tol/r {ratio}: small-cusp / exact = {got}, want {want}"
            );
        }
    }
}

#[test]
fn the_stepdown_leaves_the_same_cusp_above_tol_on_a_45_degree_wall() {
    // Rings `dz` apart in Z on a wall 45° from vertical are `√2·dz`
    // apart along the wall: the stepover's spacing, and its cusp.
    for r in [0.5, 1.0, 3.0, 6.0] {
        for (ratio, factor) in READINGS {
            let tol = ratio * r;
            let along = scallop_stepdown(r, tol) * std::f64::consts::SQRT_2;
            let h = exact_cusp(r, along);
            assert!(
                (h / tol - factor).abs() <= 1e-8,
                "r {r} tol/r {ratio}: 45° cusp {}·tol, documented {factor}·tol",
                h / tol
            );
        }
    }
}
