//! The Rotary Guided door (#6462): Rotary Flow's numbers plus the
//! axial window, finite with its start before its end. A stated lead
//! or lag passes here and is refused by name at generate (the
//! kernel's radial-pose law, until #6467's shank sweep), so the panel
//! can show why. Its own file keeps `sane.rs` to a one-line dispatch.
//!
//! Provenance: our own parameter law (#6462); no vendor material.

use super::params::OpParams;

/// The window law alone, so the field refusal can name `axial_window`.
#[must_use]
pub fn window_sane(w: Option<[f64; 2]>) -> bool {
    w.is_none_or(|[a, b]| a.is_finite() && b.is_finite() && a < b)
}

/// The guided op's numbers are storable; false for any other kind.
pub(super) fn is_sane(p: &OpParams) -> bool {
    let OpParams::RotaryGuided {
        tolerance,
        stepover,
        clearance_z,
        retract_z,
        feed,
        plunge_feed,
        climb: _,
        lateral_shift,
        stock_to_leave,
        stepdown,
        max_passes,
        axial_window,
        lead_deg,
        lag_deg,
        max_tilt_deg,
        pass_lead,
        stated_axis,
    } = p
    else {
        return false;
    };
    let pos = |v: f64| v.is_finite() && v > 0.0;
    let angle = |v: &f64| v.is_finite() && v.abs() <= 90.0;
    let direction = |v: &Option<[f64; 3]>| {
        v.is_none_or(|d| d.iter().all(|x| x.is_finite()) && d.iter().map(|x| x * x).sum::<f64>() > 0.0)
    };
    pos(*tolerance)
        && stepover.is_none_or(pos)
        && clearance_z.is_sane()
        && retract_z.is_none_or(|r| r.is_sane())
        && pos(*feed)
        && pos(*plunge_feed)
        && angle(lead_deg)
        && angle(lag_deg)
        && *max_tilt_deg > 0.0
        && *max_tilt_deg <= 180.0
        && direction(stated_axis)
        && lateral_shift.is_finite()
        // #7409: the radial stock to leave, 0 or more.
        && stock_to_leave.is_finite()
        && *stock_to_leave >= 0.0
        // #7471: a radial depth above 0, a cap of 1 or more, and a cap
        // only on a stepdown (it caps nothing else).
        && stepdown.is_none_or(pos)
        && max_passes.is_none_or(|m| m >= 1)
        && (max_passes.is_none() || stepdown.is_some())
        && window_sane(*axial_window)
        // #6762 part 2: a tangential radius finite and above 0.
        && pass_lead.validate("").is_ok()
}
