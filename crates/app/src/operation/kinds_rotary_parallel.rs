//! The Rotary Parallel operation's seed: the radial rapids of the
//! contour twin and no stepdown. Split out of `kinds.rs` (#7472, the
//! 400-line law).
//!
//! Provenance: our own design notes (#2774, #7472); no vendor material
//! consulted.

use super::{Carried, OpParams, RadialHeight, RadialSource};

pub(super) fn seed_rotary_parallel(c: &Carried) -> OpParams {
    OpParams::RotaryParallel {
        pass_lead: crate::multiaxis::RotaryLead::None,
        tolerance: 0.05,
        chord_tolerance: None,
        stepover: None,
        clearance_z: c.clearance,
        retract_z: None,
        top_z: c.top,
        bottom_z: c.bottom,
        // #2774 + #3490 review F3: the same radial rapids as the contour
        // twin, with the retract hop SEEDED BELOW clearance (the #4005
        // rule) so the relink's `min(retract, clearance)` does not drop it.
        // The band's Top/Bottom stay the author's planes: a stated radius
        // there moves the raster's radial window, and that is the author's
        // choice, not a seed's.
        clearance_r: Some(RadialHeight::of(RadialSource::StockOd, 10.0)),
        retract_r: Some(RadialHeight::of(RadialSource::StockOd, 5.0)),
        top_r: None,
        bottom_r: None,
        feed: c.feed,
        plunge_feed: c.plunge,
        climb: c.climb,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        stated_axis: None,
        picks: crate::path_picks::PathPicks::default(),
    }
}
