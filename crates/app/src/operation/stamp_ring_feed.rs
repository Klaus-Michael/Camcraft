//! The scoped salt for the corrected 3D roughing feeds. An Adaptive
//! level may use Offset rings (shells, rest, picks or a planner fallback),
//! whose feed now loses the chip-thinning raise. Also the optional 3D Pocket
//! feed optimisation now retains a move's own lower feed, in any strategy.
//! These are input scopes: whether an Adaptive level falls back to rings
//! depends on the geometry and previous stock, so it cannot be known from
//! its parameters alone. Other operation families and stated full-width
//! loads without feed optimisation keep their existing digests.
//! Provenance: our own staleness design (`stamp`) and ring feed law.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PocketStrategy;

pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    #[cfg(test)]
    if super::test_modules::ring_feed_tests::skip_salt() {
        return;
    }
    let (strategy, load) = match params {
        OpParams::Pocket3D { feed_opt: true, .. } => {
            // Optimisation can also overwrite the base feed of a non-Adaptive
            // move. Salt this input irrespective of the level's strategy.
            h.write(b"3d-rough-feed-ceiling");
            return;
        }
        OpParams::Pocket3D {
            strategy,
            optimal_load,
            ..
        }
        | OpParams::MultiAxisRough {
            strategy,
            optimal_load,
            ..
        }
        | OpParams::RotaryOffset {
            strategy,
            optimal_load,
            ..
        } => (*strategy, *optimal_load),
        _ => return,
    };
    if strategy == PocketStrategy::Adaptive {
        let factor = camcraft_tools::cutting::thinning_factor(load);
        if factor.is_finite() && factor > 0.0 && factor < 1.0 {
            h.write(b"3d-rough-feed-ceiling");
        }
    }
}
