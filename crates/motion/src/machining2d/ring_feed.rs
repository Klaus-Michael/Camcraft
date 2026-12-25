//! The feed of an Adaptive pocket's Offset-rings fallback (issue #7113).
//! Provenance: radial chip thinning (hex = fz * 2 sqrt(r - r^2), r = ae/D;
//! machining handbooks), read through `camcraft_tools::cutting::thinning_factor`.
//!
//! The feed of an Adaptive op holds chip thinning for its optimal load
//! (`apply_cutting_data` raises fz by 1 / factor). The fallback rings cut
//! up to the full tool width (a narrow channel is almost a slot), so they
//! run at the op feed times the factor - the feed without the thinning -
//! and the note says so. A hand-set feed is only lowered, never raised.

use crate::cl::PathBuilder;

use super::pocket::{PocketParams, PocketStrategy};

/// The cutting feed for passes that `actual` planned in an op of
/// `p.strategy`: `p.feed`, except an Adaptive op whose passes are the
/// Offset rings, which runs without the chip thinning of its load (said
/// once on the path).
pub(super) fn ring_feed(b: &mut PathBuilder, p: &PocketParams, actual: PocketStrategy) -> f64 {
    if p.strategy != PocketStrategy::Adaptive || actual != PocketStrategy::OffsetRings {
        return p.feed;
    }
    rings_feed(b, p.feed, p.optimal_load)
}

/// The feed of Offset rings in an Adaptive op of the feed `op_feed` and the
/// optimal load `load`: the 2D fallback above, and each 3D level that the HSM
/// plan did not plan (`machining3d::ring_feed3d`, #8611). Said once on the path.
pub(crate) fn rings_feed(b: &mut PathBuilder, op_feed: f64, load: f64) -> f64 {
    let factor = camcraft_tools::cutting::thinning_factor(load);
    if !(factor.is_finite() && factor > 0.0 && factor < 1.0) {
        return op_feed;
    }
    let feed = op_feed * factor;
    b.note_once(&format!(
        "adaptive: the op feed {op_feed:.0} mm/min holds chip thinning for an optimal load of {:.0}% of D; \
         the Offset rings cut up to the full tool width, so they run at {feed:.0} mm/min",
        load * 100.0
    ));
    feed
}
