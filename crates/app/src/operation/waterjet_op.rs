//! The Waterjet Profile operation's seed and generation (#1883): the
//! op's stored numbers resolved against the world (heights, the
//! nozzle's kerf), the picked contours or the model's through-
//! silhouette as the geometry, and `waterjet::waterjet_profile` run
//! over them.
//!
//! Provenance: our own glue over the motion crate's waterjet generator,
//! whose module head cites the public sources (general abrasive-waterjet
//! practice; RS-274 / ISO 6983).

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::machining2d::GenError;
use crate::sheet::rules::PathRules;
use crate::tools::{Tool, ToolKind};
use crate::verify::Warning;
use crate::path_picks::PathPicks;
use crate::waterjet::{waterjet_profile_picked_ruled, LeadShape, OpenSide, WaterjetParams};

use super::kinds::Carried;
use super::sheet_profile::{SheetProfile, SheetSource};
use super::types::{JetLead, JetSide, OpParams, WaterjetOp};
use super::ResolvedHeights;

/// The waterjet draft: the carried heights (sheet top and bottom), the
/// nozzle's own kerf, computer compensation, arc leads of 3 mm in and
/// 2 mm out, open runs on their centre line, no tabs, arcs kept, and a
/// conservative feed and dwell for the user to state from the cut data.
pub(super) fn seed_waterjet_profile(c: &Carried) -> OpParams {
    OpParams::WaterjetProfile(WaterjetOp {
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        kerf: None,
        control_comp: false,
        reversed: false,
        lead: JetLead::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: JetSide::Center,
        tabs: None,
        feed: 100.0,
        pierce_time: 1.0,
        abrasive_delay: 0.0,
        use_recipe: false,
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
pub fn waterjet_params(op: &WaterjetOp, tool: &Tool, hs: &ResolvedHeights, model_excess: f64) -> Result<WaterjetParams, GenError> {
    if tool.kind != ToolKind::Waterjet {
        return Err(GenError::Invalid(format!(
            "a waterjet profile mounts a waterjet nozzle, not a {} - its diameter is the kerf width",
            tool.kind
        )));
    }
    if let Some(why) = crate::waterjet_tools::refusal(tool) {
        return Err(GenError::Invalid(format!("waterjet profile: {why}")));
    }
    let (Some(top), Some(bottom)) = (hs.top, hs.bottom) else {
        return Err(GenError::Invalid("waterjet profile: the sheet's top and bottom must both resolve".into()));
    };
    if !(top.is_finite() && bottom.is_finite()) || bottom > top {
        return Err(GenError::Invalid(format!(
            "waterjet profile: the sheet's bottom ({bottom:.3}) stands above its top ({top:.3})"
        )));
    }
    Ok(WaterjetParams {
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
        pierce_time: op.pierce_time,
        abrasive_delay: op.abrasive_delay,
        linearize: op.linearize,
        feed: op.feed,
        clearance_z: hs.clearance,
        cut_z: top,
        model_excess,
        voice: camcraft_motion::sheet::Voice::WATERJET,
        finish: op.finish,
        leads: op.leads.clone(),
    })
}

/// Generate: the process's own inputs first (the tool, the sheet, the
/// kerf), then the geometry `source` prepares (#5858), then the cut.
pub(super) fn generate_waterjet<B, P>(
    op: &WaterjetOp,
    tool: &Tool,
    hs: &ResolvedHeights,
    source: SheetSource<'_, B, P>,
) -> Result<(Toolpath, Vec<Warning>), GenError>
where
    B: FnOnce() -> Result<Region, GenError>,
    P: FnOnce() -> Option<Region>,
{
    let p = waterjet_params(op, tool, hs, source.model_excess)?;
    let profile = source.prepare("waterjet profile", op.leads.edge_start)?;
    // #3983: the operation's start and exit picks, in model XY;
    // #5052: the path rules slow the jet where they hold.
    cut_waterjet_picked_ruled(&p, &profile, &op.picks, &op.rules)
}

/// The cut over a prepared profile (#5858): the kerf may never reach
/// `profile.part`, judged with the model's excess `p` carries.
pub fn cut_waterjet(p: &WaterjetParams, profile: &SheetProfile) -> Result<(Toolpath, Vec<Warning>), GenError> {
    cut_waterjet_picked_ruled(p, profile, &PathPicks::default(), &PathRules::default())
}

/// [`cut_waterjet`] under the op's path rules and action points (#5052).
pub fn cut_waterjet_ruled(p: &WaterjetParams, profile: &SheetProfile, rules: &PathRules) -> Result<(Toolpath, Vec<Warning>), GenError> {
    cut_waterjet_picked_ruled(p, profile, &PathPicks::default(), rules)
}

/// [`cut_waterjet`] under the operation's start and exit picks (#3983).
pub fn cut_waterjet_picked(p: &WaterjetParams, profile: &SheetProfile, picks: &PathPicks) -> Result<(Toolpath, Vec<Warning>), GenError> {
    cut_waterjet_picked_ruled(p, profile, picks, &PathRules::default())
}

/// [`cut_waterjet`] under the picks (#3983) and the path rules (#5052)
/// together: the operation's own entry.
pub fn cut_waterjet_picked_ruled(
    p: &WaterjetParams,
    profile: &SheetProfile,
    picks: &PathPicks,
    rules: &PathRules,
) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let path = waterjet_profile_picked_ruled(&profile.loops, &profile.chains, &profile.part, p, (picks, profile.plate.as_ref()), rules)?;
    Ok((path, Vec::new()))
}

/// The lead door of a waterjet or laser profile with its mounted tool
/// (#5107, as `plasma_op::torch_gate` for the torch): a profile whose
/// kerf is the tool's own is judged against that tool's diameter when it
/// is made, edited or re-tooled. `None` for every other kind and for a
/// sane plan.
#[must_use]
pub fn sheet_leads_refusal(params: &OpParams, tool: Option<&Tool>) -> Option<String> {
    let dia = |kind: ToolKind| tool.filter(|t| t.kind == kind).map(|t| t.diameter);
    match params {
        OpParams::WaterjetProfile(op) => op.leads_refusal_with(dia(ToolKind::Waterjet)),
        OpParams::LaserProfile(op) => op.leads_refusal_with(dia(ToolKind::Laser)),
        _ => None,
    }
}

/// [`sheet_leads_refusal`] with the op's tool read from the world by
/// name: the command door of every make, edit and re-tool.
pub fn sheet_leads_gate(world: &flecs_ecs::prelude::World, params: &OpParams, tool: &str) -> Result<(), String> {
    if !matches!(params, OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)) {
        return Ok(());
    }
    let def = crate::model::find_by_name(world, tool).and_then(|e| crate::model::tool_of(world, &e));
    sheet_leads_refusal(params, def.as_ref()).map_or(Ok(()), Err)
}
