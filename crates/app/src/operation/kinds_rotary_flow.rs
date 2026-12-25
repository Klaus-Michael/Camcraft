//! The Rotary Flow operation's seed, moved verbatim out of `kinds.rs`
//! (the 400-line law).
//!
//! Provenance: our own design notes (#2826); no vendor material
//! consulted.

use super::{Carried, OpParams};

/// The flow seed (#2826): the parallel's pose at rest and the twins'
/// carried pace, with NO station window to carry - the picked guide
/// chains bound the band, so the top/bottom folds stay home. The
/// heights seed as the lying bar's own radial reading: the stock top
/// plus the fold's hop, a radius above the stock's max radius on a
/// centreline-anchored offset (#2774), and the kernel's own guard
/// refuses the number that does not clear the work.
pub(super) fn seed_rotary_flow(c: &Carried) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: None,
        clearance_z: c.clearance,
        retract_z: None,
        feed: c.feed,
        plunge_feed: c.plunge,
        climb: c.climb,
        link_style: crate::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        stated_axis: None,
    }
}
