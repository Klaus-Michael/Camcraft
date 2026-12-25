//! The scoped salt of #8191: each finishing curve that walks the march
//! holds its chords to 0.005 mm (`finishing3d::MARCH_CHORD_CAP`), which the
//! raster alone did before. The path gains points on unchanged inputs, and
//! the cache made before holds the deeper chords, so it reads Stale once.
//! Only an operation whose own budget is over the cap is salted: at a
//! tolerance of 0.02 mm or finer, or with a stated chord tolerance of 0.005
//! mm or finer, no move changes and the stamp stays. The raster patterns,
//! the patterns with no march, and every other kind, keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::{FinishPattern, MARCH_CHORD_CAP};

/// Whether #8191 lowered this op's chord budget.
pub(super) fn applies(params: &OpParams) -> bool {
    use FinishPattern::{Contour, Flat, Flow, Morph, MorphSpiral, Project, Radial, Spiral};
    let (tolerance, chord) = match params {
        OpParams::Finish3D {
            pattern: Radial | Spiral | MorphSpiral | Contour | Project | Flat | Morph | Flow,
            tolerance,
            chord_tolerance,
            ..
        }
        | OpParams::Flow5D { tolerance, chord_tolerance, .. } => (*tolerance, *chord_tolerance),
        _ => return false,
    };
    // `finishing3d::chord_budget`'s own split, from the op's two numbers.
    chord.unwrap_or(f64::INFINITY).min(tolerance * 0.25) > MARCH_CHORD_CAP
}

/// Write the #8191 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"march-chord-cap-8191");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_CHORD_CAP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CHORD_CAP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const BALL: &str = "BN-0600";

    /// `kind` at its seed, with the pattern (3D Finish), tolerance and chord given.
    fn op(kind: OpType, want: Option<FinishPattern>, tol: f64, stated: Option<f64>) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        match &mut p {
            OpParams::Finish3D { pattern, tolerance, chord_tolerance, .. } => {
                *pattern = want.expect("a pattern");
                (*tolerance, *chord_tolerance) = (tol, stated);
            }
            OpParams::Flow5D { tolerance, chord_tolerance, .. } => (*tolerance, *chord_tolerance) = (tol, stated),
            _ => {}
        }
        p
    }

    #[test]
    fn a_cache_saved_before_8191_reads_stale_only_where_the_cap_lowers_the_budget() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_CHORD_CAP_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, BALL, &part, p, "Op", None).expect("digest");
                SKIP_CHORD_CAP_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        use FinishPattern::*;
        let marched = [Radial, Spiral, MorphSpiral, Contour, Project, Flat, Morph, Flow]
            .map(|p| (OpType::Finish3D, Some(p)))
            .into_iter()
            .chain([(OpType::Flow5D, None)]);
        for (kind, pattern) in marched {
            for (tol, stated) in [(0.05, None), (0.05, Some(0.01)), (0.021, None)] {
                assert!(moved(&op(kind, pattern, tol, stated)), "{kind:?} {pattern:?} at {tol}, chord {stated:?}: Stale once");
            }
            for (tol, stated) in [(0.02, None), (0.01, None), (0.05, Some(0.005)), (0.05, Some(0.001))] {
                assert!(!moved(&op(kind, pattern, tol, stated)), "{kind:?} {pattern:?} at {tol}, chord {stated:?}: no move changes");
            }
        }
        for pattern in [Parallel, ParallelMulti, Scallop, SteepShallow, Ramp, Blend, Waterline, Pencil, Corner, Geodesic] {
            assert!(!moved(&op(OpType::Finish3D, Some(pattern), 0.05, None)), "{pattern:?} keeps its stamp");
        }
        for kind in [OpType::Parallel5D, OpType::Swarf, OpType::RotaryParallel, OpType::Contour5D, OpType::Pocket3D, OpType::Pocket] {
            assert!(!moved(&op(kind, None, 0.05, None)), "{kind:?} keeps its stamp");
        }
    }
}
