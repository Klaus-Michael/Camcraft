//! The operations suite's Rotary Parallel fixture: the turned bar's
//! raster at 2 mm, no stock to leave, no stepdown. Split out of
//! `operations.rs` (#7472, the 400-line law).
//! Provenance: our own test fixture.

use camcraft_app::operation::{Height, OpParams};

pub(super) fn rotary_parallel_params(top_z: f64, bottom_z: f64) -> OpParams {
    OpParams::RotaryParallel {
        pass_lead: Default::default(),
        tolerance: 0.1,
        chord_tolerance: None,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(bottom_z),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}
