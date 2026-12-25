//! #6884: `wcs_tools::wcs_location` turns an `Alignment`'s roll/pitch/yaw
//! into the frame's quaternion. The builder alone (`quat_from_euler`)
//! returns the identity for a non-finite angle, so without this guard an
//! agent's alignment carrying a NaN would have landed the work offset
//! unrotated and reported success. These are the punches that prove the
//! guard: the law's own words, and - for the finite case beside it - that a
//! real alignment still lands on exactly the quaternion the GUI builds.
//!
//! The guard is reached here rather than through the JSON-RPC surface
//! because `set_wcs_from_features` derives its `Alignment` from picks
//! (`pick::align_roles`), which cannot produce a non-finite angle; the guard
//! is the last line in front of the frame, so it is pinned where it lives.
//! Provenance: our own tests over our own tool surface.
//! Gate map: covers app::mcp::wcs_tools.

use super::*;

/// An upright frame at the origin: no turn, the world's own axes.
fn upright() -> Alignment {
    Alignment {
        pos: [1.0, 2.0, 3.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    }
}

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "WCS not set:";
const LAW: &str = "rotation angles must be finite";

#[test]
fn a_non_finite_angle_in_the_alignment_is_refused_and_places_nothing() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for at in 0..3 {
            let mut a = upright();
            match at {
                0 => a.roll_deg = bad,
                1 => a.pitch_deg = bad,
                _ => a.yaw_deg = bad,
            }
            let err = wcs_location(&a).expect_err("a non-finite angle is refused");
            assert!(err.contains(VERB) && err.contains(LAW), "axis {at} {bad}: {err}");
        }
    }
}

#[test]
fn a_finite_alignment_is_the_guis_own_quaternion() {
    let a = Alignment { roll_deg: 30.0, pitch_deg: -15.0, yaw_deg: 90.0, ..upright() };
    let loc = wcs_location(&a).expect("finite angles");
    assert_eq!(loc.rot, from_euler_degrees([30.0, -15.0, 90.0]).expect("finite"));
    assert_eq!([loc.pos.x, loc.pos.y, loc.pos.z], [1.0, 2.0, 3.0], "the law's position rides through");
}
