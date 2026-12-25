//! The Rotary Guided file mirror (#6462): the op's numbers as plain
//! keys, Rotary Flow's grammar plus the axial window. Additive - no
//! older file names the kind (an older reader refuses the unknown
//! `rotary_guided` arm by name), so absent keys need no migration:
//! blank options stay off the file, and a 0 shift is not written.
//! The tangential lead (#6762 part 2) is written only when it is on:
//! absent is off, so every older file loads and resaves unchanged.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;
use crate::multiaxis::RotaryLead;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RotaryGuidedDto {
    pub tolerance: f64,
    /// Absent follows the scallop law from the tolerance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepover: Option<f64>,
    /// Ball-center radius of the clearance cylinder about the axis.
    pub clearance_z: HeightDto,
    /// Ball-center radius of the pass-link cylinder; absent links at
    /// clearance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retract_z: Option<HeightDto>,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
    /// Absent is 0, the unshifted program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lateral_shift: Option<f64>,
    /// `[from, to]` along the axis from the work offset origin; absent
    /// machines the model's whole axial extent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axial_window: Option<[f64; 2]>,
    pub lead_deg: f64,
    pub lag_deg: f64,
    pub max_tilt_deg: f64,
    /// #6762 part 2: the tangential lead; absent is off (the radial
    /// plunge and lift).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_lead: Option<RotaryLeadDto>,
    /// The op's own stated rotation axis; absent follows the machine,
    /// else the fit (the twins' law).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stated_axis: Option<[f64; 3]>,
    /// #7409: the radial stock to leave, mm; absent is 0, the program
    /// on the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_to_leave: Option<f64>,
    /// #7471: the radial stepdown, mm; absent is one level (the
    /// program as it was).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepdown: Option<f64>,
    /// #7471: the cap on the stepdown's levels; absent sets no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_passes: Option<u32>,
}

impl RotaryGuidedDto {
    /// The op's numbers as keys: a 0 shift is not written. A non-guided
    /// `p` is read through the kind's retype, as `ProbeDto` does.
    pub(super) fn from_op(p: &OpParams) -> Self {
        let OpParams::RotaryGuided {
            tolerance,
            stepover,
            clearance_z,
            retract_z,
            feed,
            plunge_feed,
            climb,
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
            return Self::from_op(&crate::operation::retype_params(
                p,
                crate::operation::OpType::RotaryGuided.ordinal(),
            ));
        };
        RotaryGuidedDto {
            tolerance: *tolerance,
            stepover: *stepover,
            clearance_z: (*clearance_z).into(),
            retract_z: (*retract_z).map(Into::into),
            feed: *feed,
            plunge_feed: *plunge_feed,
            climb: *climb,
            lateral_shift: (*lateral_shift != 0.0).then_some(*lateral_shift),
            axial_window: *axial_window,
            lead_deg: *lead_deg,
            lag_deg: *lag_deg,
            max_tilt_deg: *max_tilt_deg,
            pass_lead: RotaryLeadDto::of(*pass_lead),
            stated_axis: *stated_axis,
            stock_to_leave: (*stock_to_leave != 0.0).then_some(*stock_to_leave),
            stepdown: *stepdown,
            max_passes: *max_passes,
        }
    }

    pub(super) fn to_params(&self) -> OpParams {
        OpParams::RotaryGuided {
            tolerance: self.tolerance,
            stepover: self.stepover,
            clearance_z: self.clearance_z.into(),
            retract_z: self.retract_z.map(Into::into),
            feed: self.feed,
            plunge_feed: self.plunge_feed,
            climb: self.climb,
            lateral_shift: self.lateral_shift.unwrap_or(0.0),
            stock_to_leave: self.stock_to_leave.unwrap_or(0.0),
            stepdown: self.stepdown,
            max_passes: self.max_passes,
            axial_window: self.axial_window,
            lead_deg: self.lead_deg,
            lag_deg: self.lag_deg,
            max_tilt_deg: self.max_tilt_deg,
            pass_lead: self.pass_lead.map_or(RotaryLead::None, RotaryLeadDto::lead),
            stated_axis: self.stated_axis,
        }
    }
}
