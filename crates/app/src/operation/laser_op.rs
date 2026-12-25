//! The Laser Profile operation's seed and generation (#4081): the op's
//! stored numbers resolved against the world (heights, the laser head's
//! kerf), the picked contours or the model's through-silhouette as the
//! geometry, and `laser::laser_profile` run over them.
//!
//! Provenance: our own glue over the motion crate's laser generator,
//! whose module head cites the public sources (general laser-cutting
//! practice; RS-274 / ISO 6983).

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::laser::{laser_profile_on_plate_ruled, LaserParams, LeadShape, OpenSide};
use crate::machining2d::GenError;
use crate::sheet::rules::PathRules;
use crate::tools::{Tool, ToolKind};
use crate::verify::Warning;

use super::kinds::Carried;
use super::sheet_profile::{SheetProfile, SheetSource};
use super::types::{JetLead, JetSide, LaserOp, OpParams};
use super::ResolvedHeights;

/// The laser draft: the carried heights (sheet top and bottom), the
/// head's own kerf, computer compensation, arc leads of 2 mm in and
/// 1 mm out, open runs on their centre line, no tabs, arcs kept, and a
/// low feed and power for the user to state from the cut data.
pub(super) fn seed_laser_profile(c: &Carried) -> OpParams {
    OpParams::LaserProfile(LaserOp {
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        kerf: None,
        control_comp: false,
        reversed: false,
        lead: JetLead::Arc,
        lead_in: 2.0,
        lead_out: 1.0,
        open_side: JetSide::Center,
        tabs: None,
        feed: 600.0,
        power: 50.0,
        pierce_time: 0.5,
        linearize: None,
        picks: crate::path_picks::PathPicks::default(),
        finish: crate::sheet::ContourFinish::default(),
        leads: Default::default(),
        rules: crate::sheet::rules::PathRules::default(),
    })
}

/// The generator's numbers from the op's and the world's.
///
/// `model_excess` is how much coarser than promised the model the part
/// silhouette is read from is (#1053): the kerf law gives it back.
pub fn laser_params(op: &LaserOp, tool: &Tool, hs: &ResolvedHeights, model_excess: f64) -> Result<LaserParams, GenError> {
    if tool.kind != ToolKind::Laser {
        return Err(GenError::Invalid(format!(
            "a laser profile mounts a laser head, not a {} - its diameter is the kerf width",
            tool.kind
        )));
    }
    if let Some(why) = crate::laser_tools::refusal(tool) {
        return Err(GenError::Invalid(format!("laser profile: {why}")));
    }
    let (Some(top), Some(bottom)) = (hs.top, hs.bottom) else {
        return Err(GenError::Invalid("laser profile: the sheet's top and bottom must both resolve".into()));
    };
    if !(top.is_finite() && bottom.is_finite()) || bottom > top {
        return Err(GenError::Invalid(format!(
            "laser profile: the sheet's bottom ({bottom:.3}) stands above its top ({top:.3})"
        )));
    }
    Ok(LaserParams {
        kerf: op.kerf.unwrap_or(tool.diameter),
        control_comp: op.control_comp,
        reversed: op.reversed,
        lead_shape: match op.lead {
            JetLead::Arc => LeadShape::Arc,
            JetLead::Straight => LeadShape::Straight,
        },
        lead_in: op.lead_in,
        lead_out: op.lead_out,
        open_side: match op.open_side {
            JetSide::Center => OpenSide::Center,
            JetSide::Left => OpenSide::Left,
            JetSide::Right => OpenSide::Right,
        },
        tabs: op.tabs.as_ref().map(super::types::JetTabsOp::to_sheet),
        power: op.power,
        pierce_time: op.pierce_time,
        linearize: op.linearize,
        feed: op.feed,
        clearance_z: hs.clearance,
        cut_z: top,
        model_excess,
        finish: op.finish,
        leads: op.leads.clone(),
    })
}

/// Generate: the process's own inputs first (the tool, the sheet, the
/// kerf), then the geometry `source` prepares (#5858), then the cut.
pub(super) fn generate_laser<B, P>(
    op: &LaserOp,
    tool: &Tool,
    hs: &ResolvedHeights,
    source: SheetSource<'_, B, P>,
) -> Result<(Toolpath, Vec<Warning>), GenError>
where
    B: FnOnce() -> Result<Region, GenError>,
    P: FnOnce() -> Option<Region>,
{
    let p = laser_params(op, tool, hs, source.model_excess)?;
    let profile = source.prepare("laser profile", op.leads.edge_start)?;
    // #5052: the path rules slow the beam where they hold.
    cut_laser_ruled(&p, &profile, &op.rules)
}

/// The cut over a prepared profile (#5858): the kerf may never reach
/// `profile.part`, judged with the model's excess `p` carries.
pub fn cut_laser(p: &LaserParams, profile: &SheetProfile) -> Result<(Toolpath, Vec<Warning>), GenError> {
    cut_laser_ruled(p, profile, &PathRules::default())
}

/// [`cut_laser`] under the op's path rules and action points (#5052).
pub fn cut_laser_ruled(p: &LaserParams, profile: &SheetProfile, rules: &PathRules) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let path = laser_profile_on_plate_ruled(&profile.loops, &profile.chains, &profile.part, p, profile.plate.as_ref(), rules)?;
    Ok((path, Vec::new()))
}
