//! The Rotary Flow door (#2826): the twins' shape minus the station
//! window the picks replace - the same pose door, the same
//! stated-direction law, the raster's derived stepover, and heights
//! read as radii (their own guard lives in the kernel, against the
//! work's true radius). Split out of `sane.rs` (#7472, the 400-line
//! law).
//!
//! Provenance: our own parameter law (#2826, #7470); no vendor material.

use super::OpParams;

/// The flow op's numbers are storable; false for any other kind.
pub(super) fn is_sane(p: &OpParams) -> bool {
    let OpParams::RotaryFlow {
        tolerance,
        stepover,
        clearance_z,
        retract_z,
        feed,
        plunge_feed,
        climb: _,
        link_style: _,
        lateral_shift,
        stock_to_leave,
        stepdown,
        max_passes,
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
        // #6762 part 1b: a tangential radius finite and above 0.
        && pass_lead.validate("").is_ok()
        && angle(lead_deg)
        && angle(lag_deg)
        && *max_tilt_deg > 0.0
        && *max_tilt_deg <= 180.0
        && direction(stated_axis)
        // #6037: any finite shift; its reach against the
        // work is the kernel's own refusal, by name.
        && lateral_shift.is_finite()
        // #7409: the radial stock to leave, 0 or more.
        && stock_to_leave.is_finite()
        && *stock_to_leave >= 0.0
        // #7470: a radial depth above 0, a cap of 1 or more,
        // and a cap only on a stepdown (it caps nothing else).
        && stepdown.is_none_or(pos)
        && max_passes.is_none_or(|m| m >= 1)
        && (max_passes.is_none() || stepdown.is_some())
}

/// The tangential lead radius of Rotary Guided (#6762 part 2) or Rotary
/// Flow (part 1b), refused in the kernel's words under the op's name.
pub(super) fn lead_refusal(p: &OpParams, lead: crate::multiaxis::RotaryLead) -> Option<String> {
    let kind = if matches!(p, OpParams::RotaryFlow { .. }) { "Rotary Flow" } else { "Rotary Guided" };
    lead.validate(kind).err().map(|e| e.to_string())
}
