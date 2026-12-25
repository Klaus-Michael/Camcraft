//! The scoped salt of #8416: `finishing3d::march::diagonal_ok` now checks
//! each support probe down to `TOUCH_EPS` (instead of `p.tolerance`) and
//! finishes with `gaplink::straight_ok` for exact segment-triangle
//! clearance. Where a diagonal link previously dipped into a ridge, it
//! now falls back to the hop on unchanged inputs, so caches saved before
//! read Stale once. Only 3D Finish operations that can walk `emit_runs`
//! with `ramp` enabled are salted: `FinishPattern::Ramp` (which forces
//! `ramp` on) and any other pattern with `emit_runs` when `ramp` is
//! `true`. Patterns without `emit_runs`, `ramp: false` on other
//! patterns, and every other operation kind keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8118 / #8208 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::FinishPattern;

/// Whether this op's generated path can call `finishing3d::march::diagonal_ok`.
pub(super) fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Finish3D { pattern: FinishPattern::Ramp, .. } => true,
        OpParams::Finish3D { ramp: true, pattern, .. } => {
            !matches!(pattern, FinishPattern::Waterline | FinishPattern::Pencil | FinishPattern::Corner | FinishPattern::Geodesic)
        }
        _ => false,
    }
}

/// Write the #8416 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ramp-diagonal-exact-8416");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RAMP_DIAGONAL_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAMP_DIAGONAL_SALT.with(std::cell::Cell::get)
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

    #[test]
    fn a_cache_saved_before_8416_reads_stale_only_for_finish3d_with_ramp() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_RAMP_DIAGONAL_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, BALL, &part, p, "Op", None).expect("digest");
                SKIP_RAMP_DIAGONAL_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let finish = |want: FinishPattern, on: bool| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            if let OpParams::Finish3D { pattern, ramp, .. } = &mut p {
                *pattern = want;
                *ramp = on;
            }
            p
        };
        use FinishPattern::*;
        assert!(moved(&finish(Ramp, false)), "Ramp pattern forces ramp on: Stale once");
        assert!(moved(&finish(Ramp, true)), "Ramp pattern with ramp on: Stale once");
        for pattern in [
            Parallel, ParallelMulti, Scallop, SteepShallow, Blend, Radial, Spiral, MorphSpiral, Contour, Project, Flat, Morph, Flow,
        ] {
            assert!(moved(&finish(pattern, true)), "{pattern:?} with ramp on calls diagonal_ok: Stale once");
            assert!(!moved(&finish(pattern, false)), "{pattern:?} with ramp off keeps its stamp");
        }
        for pattern in [Waterline, Pencil, Corner, Geodesic] {
            assert!(!moved(&finish(pattern, true)), "{pattern:?} does not walk emit_runs: keeps its stamp");
            assert!(!moved(&finish(pattern, false)), "{pattern:?} keeps its stamp");
        }
        for kind in [OpType::Parallel5D, OpType::Flow5D, OpType::Swarf, OpType::RotaryParallel, OpType::Pocket3D, OpType::Pocket, OpType::Contour] {
            assert!(!moved(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp");
        }
    }
}
