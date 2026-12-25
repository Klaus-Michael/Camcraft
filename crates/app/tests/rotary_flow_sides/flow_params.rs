//! The Rotary Flow params fixture, moved verbatim out of `rotary_flow_sides.rs` (the 400-line
//! law).
//!
//! Provenance: our own test fixture; no vendor material.

use super::*;

pub(super) fn flow() -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(4.0),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}
