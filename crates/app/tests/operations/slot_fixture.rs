//! The Slot1 fixture, moved verbatim out of `operations.rs` (the 400-line
//! law).
//!
//! Provenance: our own test fixture; no vendor material.

use super::*;

/// Slot1's fixture (M8.2 C): a 40 mm channel 12 wide, cut to z = -6 in
/// three levels. With the 6 mm EM the cutter-center stadium stands 3 mm
/// either side of the axis - room for a 2 mm orbit, none for a 4 mm one.
pub(super) fn slot_params() -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: camcraft_app::geo2d::Point2::new(0.0, 10.0),
        b: camcraft_app::geo2d::Point2::new(40.0, 10.0),
        width: 12.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(5.0),
        retract_z: None,
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-6.0),
        stepdown: 3.0,
        stepover: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0, blend_turns: false, blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}
