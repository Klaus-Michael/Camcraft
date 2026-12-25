//! The 3D Finish arm for a flat end mill or bull-nose (#1531): its own
//! door, then `finishing3d::shaped_waterline`. The ball arm is untouched.
//!
//! Provenance: our own wiring of the operation's params to the motion
//! crate's planner. No vendor material consulted.

use crate::cl::Toolpath;
use crate::finishing3d::{self, FinishPattern, GapLink};
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::tools::Tool;

use super::heights::ResolvedHeights;
use super::material::req_z;
use super::OpParams;

/// The options the shaped Waterline does not read yet. Each one stated is
/// refused by name - never silently dropped from the cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Unsupported {
    pub(super) area_controls: bool,
    pub(super) picked_faces: bool,
    pub(super) avoid: bool,
    pub(super) path_picks: bool,
}

/// The tool and heights of the job, in the generator's frame.
pub(super) struct Job<'a> {
    pub(super) tool_name: &'a str,
    pub(super) tool: &'a Tool,
    pub(super) hl: &'a ResolvedHeights,
    /// The stock top in the generator's frame (#2004).
    pub(super) stock_top: Option<f64>,
}

/// Why this 3D Finish cannot run with a flat end mill or bull-nose, by
/// name, or `None`.
fn refusal(params: &OpParams, job: &Job, off: Unsupported) -> Option<String> {
    let OpParams::Finish3D {
        stepdown,
        waterlines,
        fill_openings,
        ramp,
        entry_ramp,
        gap_link,
        chord_tolerance,
        boundary_pass,
        holder_tilt,
        ..
    } = params
    else {
        return Some("3D Finish params expected".into());
    };
    let (name, kind) = (job.tool_name, job.tool.kind);
    if let Some(why) = super::finish3d_tool::params_refusal(name, job.tool, params) {
        return Some(why);
    }
    let what = format!("3D Finish Waterline with the {kind} '{name}'");
    if stepdown.is_none() {
        return Some(format!("{what} steps down by a stated amount - set the stepdown"));
    }
    let unread = [
        (!*waterlines, "with the waterline pass off - enable waterlines"),
        (fill_openings.is_some(), "with 'Fill openings' - clear it"),
        (*ramp || *entry_ramp, "with ramped entries - clear 'Ramp' and 'Entry ramp'"),
        (*gap_link != GapLink::Jump, "with straight links - set the link to Jump"),
        (chord_tolerance.is_some(), "with a stated chord tolerance - set it to Auto"),
        // #5623: the tilt turns the tool about a ball's centre; this tool has none.
        (holder_tilt.is_some(), "with a holder tilt, which needs a ball-nose tool - set it to Off"),
        (*boundary_pass, "with the boundary pass - turn it off"),
        (off.area_controls, "inside area controls - reset them"),
        (off.picked_faces, "on picked faces - clear the picks"),
        (off.avoid, "beside 'Do not touch' items - clear them"),
        (off.path_picks, "from picked start or exit points - clear the picks"),
    ];
    unread.into_iter().find(|(on, _)| *on).map(|(_, fix)| format!("{what} cannot run yet {fix}"))
}

/// Plan and cut the levels, then judge the entries under the
/// centre-cutting law (`plunge_law`): a tool that is not centre-cutting
/// and plunges into `solid` is refused by name.
pub(super) fn generate(
    params: &OpParams,
    job: &Job,
    off: Unsupported,
    facets: &[Triangle],
    solid: &camcraft_motion::plunge_law::Solid,
) -> Result<Toolpath, GenError> {
    if let Some(why) = refusal(params, job, off) {
        return Err(GenError::Invalid(why));
    }
    let OpParams::Finish3D { stepdown: Some(stepdown), feed, plunge_feed, climb, pattern: FinishPattern::Waterline, .. } =
        params
    else {
        return Err(GenError::Invalid("3D Finish Waterline params expected".into()));
    };
    let stock_top_z = job
        .stock_top
        .ok_or_else(|| GenError::Invalid("3D Finish Waterline needs the top of the stock or model".into()))?;
    let spec = finishing3d::ShapedWaterline {
        diameter: job.tool.diameter,
        corner_radius: if job.tool.kind == crate::tools::ToolKind::BullNose { job.tool.corner_r } else { 0.0 },
        flute_len: job.tool.flute_len,
        top_z: req_z(job.hl.top, "Top of Part Z")?,
        bottom_z: req_z(job.hl.bottom, "Bottom of Part Z")?,
        stepdown: *stepdown,
        clearance_z: job.hl.clearance,
        retract_z: job.hl.retract,
        stock_top_z,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
    };
    let path = finishing3d::shaped_waterline(facets, &spec)?;
    camcraft_motion::plunge_law::audit(
        &path,
        job.tool.center_cutting,
        job.tool.diameter * 0.5,
        solid,
        "the Waterline's entry descent",
    )?;
    Ok(path)
}
