//! The scoped salt of #8208: the finishing march tests each step at the
//! middle of its straight chord too, not only at the middle of its curve.
//! Where a curve bends over sloped ground the path gains points on unchanged
//! inputs, and the cache made before holds the deeper chords, so it reads
//! Stale once. Each pattern whose march walks a bent curve is salted: the
//! spirals, the loops of Contour, Project and Flat, the Morph lofts and the
//! Flow lines, 5-Axis Flow with them. Whether a step bends over a slope, the
//! params alone do not show. The raster and Radial march straight lines and
//! keep every move, so they keep their stamps, as every other kind does.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::FinishPattern;

/// Whether this op's march walks a curve that can bend inside a step.
pub(super) fn applies(params: &OpParams) -> bool {
    use FinishPattern::{Contour, Flat, Flow, Morph, MorphSpiral, Project, Spiral};
    matches!(
        params,
        OpParams::Finish3D { pattern: Spiral | MorphSpiral | Contour | Project | Flat | Morph | Flow, .. } | OpParams::Flow5D { .. }
    )
}

/// Write the #8208 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"march-chord-middle-8208");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_CHORD_MIDDLE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CHORD_MIDDLE_SALT.with(std::cell::Cell::get)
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

    /// `kind` at its seed, with the pattern (3D Finish) given.
    fn op(kind: OpType, want: Option<FinishPattern>) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Finish3D { pattern, .. } = &mut p {
            *pattern = want.expect("a pattern");
        }
        p
    }

    #[test]
    fn a_cache_saved_before_8208_reads_stale_only_where_the_march_can_bend() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_CHORD_MIDDLE_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, BALL, &part, p, "Op", None).expect("digest");
                SKIP_CHORD_MIDDLE_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        use FinishPattern::*;
        for pattern in [Spiral, MorphSpiral, Contour, Project, Flat, Morph, Flow] {
            assert!(moved(&op(OpType::Finish3D, Some(pattern))), "{pattern:?} marches a bent curve: Stale once");
        }
        assert!(moved(&op(OpType::Flow5D, None)), "5-Axis Flow rides the flow lines: Stale once");
        for pattern in [Parallel, ParallelMulti, Scallop, SteepShallow, Ramp, Blend, Radial, Waterline, Pencil, Corner, Geodesic] {
            assert!(!moved(&op(OpType::Finish3D, Some(pattern))), "{pattern:?} keeps its stamp");
        }
        for kind in [OpType::Parallel5D, OpType::Swarf, OpType::RotaryParallel, OpType::Contour5D, OpType::Pocket3D, OpType::Pocket] {
            assert!(!moved(&op(kind, None)), "{kind:?} keeps its stamp");
        }
    }
}
