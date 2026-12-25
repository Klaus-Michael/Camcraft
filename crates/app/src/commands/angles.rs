//! The finite-angle law for an angle that a page, a handle drag or an MCP
//! argument names (#6884). `quat_from_euler` and `quat_from_axis_angle`
//! substitute the identity for a non-finite angle, so a NaN roll in a WCS
//! entry would place the frame unrotated, and a NaN ring-drag angle would
//! turn a part onto its shown pose - a wrong answer in silence, which the
//! Prime Directive forbids. Every caller that turns degrees or radians into
//! a world quaternion asks here first, so the law has one home in `app` and
//! the pages keep no copy of it.
//! Provenance: our own rule over published rigid-transform algebra (the
//! quaternion builders are in `camcraft-geometry`). No vendor material.

use crate::commands::CommandError;
use crate::geometry::{quat_from_axis_angle, quat_from_euler};

/// Roll, pitch, yaw in degrees as the world quaternion
/// `R = Rz(yaw) * Ry(pitch) * Rx(roll)`, refused when an angle is not
/// finite. Each page puts its own verb before the refusal, and
/// `CommandError::Invalid` its prefix: "WCS not set: invalid parameters:
/// rotation angles must be finite".
pub fn from_euler_degrees(rpy_deg: [f64; 3]) -> Result<[f64; 4], CommandError> {
    let [roll, pitch, yaw] = rpy_deg;
    if !(roll.is_finite() && pitch.is_finite() && yaw.is_finite()) {
        return Err(CommandError::Invalid("rotation angles must be finite".into()));
    }
    Ok(quat_from_euler(roll.to_radians(), pitch.to_radians(), yaw.to_radians()))
}

/// `angle_rad` about `axis` (0 = X, 1 = Y, 2 = Z) as the world quaternion,
/// refused when the axis is not X, Y or Z or the angle is not finite.
pub fn about_axis(axis: usize, angle_rad: f64) -> Result<[f64; 4], CommandError> {
    if axis > 2 {
        return Err(CommandError::Invalid(format!("axis {axis} is not X, Y or Z")));
    }
    if !angle_rad.is_finite() {
        return Err(CommandError::Invalid("the turn angle must be finite".into()));
    }
    Ok(quat_from_axis_angle(axis, angle_rad))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::IDENTITY_Q;

    /// #6884: `quat_from_euler` drops a non-finite axis to the identity, so
    /// the guard is the only thing between a NaN entry and a frame that
    /// lands unrotated.
    #[test]
    fn a_non_finite_degree_is_refused_and_never_lands_as_identity() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for at in 0..3 {
                let mut rpy = [0.0; 3];
                rpy[at] = bad;
                let err = from_euler_degrees(rpy).expect_err("a non-finite angle is refused");
                assert!(err.to_string().contains("rotation angles must be finite"), "{err}");
            }
        }
        // The builder itself would have returned the identity: this is the
        // silent wrong answer the guard exists to stop.
        assert_eq!(quat_from_euler(f64::NAN, 0.0, 0.0), IDENTITY_Q);
    }

    #[test]
    fn a_finite_degree_pair_is_the_builders_own_quaternion() {
        let q = from_euler_degrees([30.0, -15.0, 90.0]).expect("finite angles");
        assert_eq!(q, quat_from_euler(30f64.to_radians(), (-15f64).to_radians(), 90f64.to_radians()));
    }

    /// #6884: a NaN ring-drag angle must not become the identity turn, and
    /// a fourth axis is refused by name.
    #[test]
    fn a_non_finite_turn_or_a_fourth_axis_is_refused() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let err = about_axis(2, bad).expect_err("a non-finite angle is refused");
            assert!(err.to_string().contains("must be finite"), "{err}");
        }
        let err = about_axis(3, 90f64.to_radians()).expect_err("a fourth axis is refused");
        assert!(err.to_string().contains("axis 3 is not X, Y or Z"), "{err}");
        assert_eq!(about_axis(0, std::f64::consts::FRAC_PI_2).expect("finite"), quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2));
    }
}
