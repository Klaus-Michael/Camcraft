//! The scoped salt of #8118: the finishing march (`march_curve`) tests the
//! chord to a run's end and refines it like any other step, so a path with
//! a fold under such a chord gains points there on unchanged inputs. The
//! cache made before holds the deeper chord, and it reads Stale once. Each
//! kind and pattern whose path walks that march is salted; whether a run
//! ends over a fold, the params alone do not show. The patterns with no
//! march, and every other kind, keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::FinishPattern;

/// Whether this op's path walks `finishing3d::march`: the raster, the polar
/// curves, the flow and shadow curves, and the kinds that ride them.
pub(super) fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Finish3D { pattern, .. } => {
            !matches!(pattern, FinishPattern::Waterline | FinishPattern::Pencil | FinishPattern::Corner | FinishPattern::Geodesic)
        }
        OpParams::Parallel5D { .. }
        | OpParams::Swarf { .. }
        | OpParams::AdvancedSwarf { .. }
        | OpParams::RotaryParallel { .. }
        | OpParams::Flow5D { .. } => true,
        _ => false,
    }
}

/// Write the #8118 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"march-run-end-chord-8118");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RUN_END_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RUN_END_SALT.with(std::cell::Cell::get)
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
    fn a_cache_saved_before_8118_reads_stale_where_the_path_walks_the_march() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_RUN_END_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, BALL, &part, p, "Op", None).expect("digest");
                SKIP_RUN_END_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let finish = |want: FinishPattern| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            if let OpParams::Finish3D { pattern, .. } = &mut p {
                *pattern = want;
            }
            p
        };
        use FinishPattern::*;
        for pattern in [
            Parallel, ParallelMulti, Scallop, SteepShallow, Ramp, Blend, Radial, Spiral, MorphSpiral, Contour, Project, Flat, Morph, Flow,
        ] {
            assert!(moved(&finish(pattern)), "{pattern:?} walks the march: its old cache reads Stale");
        }
        for pattern in [Waterline, Pencil, Corner, Geodesic] {
            assert!(!moved(&finish(pattern)), "{pattern:?} has no march: its stamp stays");
        }
        for kind in [OpType::Parallel5D, OpType::Swarf, OpType::AdvancedSwarf, OpType::RotaryParallel, OpType::Flow5D] {
            assert!(moved(&seed_params(kind.ordinal())), "{kind:?} rides the march");
        }
        for kind in [OpType::Contour5D, OpType::RotaryContour, OpType::Pocket3D, OpType::Pocket] {
            assert!(!moved(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp");
        }
    }
}
