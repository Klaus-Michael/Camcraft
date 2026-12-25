//! Trochoidal Slot under the V2 path planner (#4897): the job's inputs for
//! `machining2d::trochoid_v2`, built from the operation's parameters and the
//! job values that `generate` resolved, each option that the V2 planner does
//! not honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/4897-v2-trochoidal-slot.md`.

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::machining2d::{self, GenError, SlotBound, V2_TROCHOIDAL_SLOT};
use crate::operation::OpParams;
use crate::operation::material::req_z;
use crate::operation::planner_choice::V2_EXPERIMENTAL;
use crate::operation::trochoid_op::trochoid_params;

use super::contour::{Job, common_refusal};

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_TROCHOIDAL_SLOT} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

fn picked(params: &OpParams) -> bool {
    matches!(params, OpParams::TrochoidalSlot { picks, .. } if !picks.is_empty())
}

/// True when V2 refuses no setting of this Trochoidal Slot by itself, so a
/// V2 path of it can exist: the stamp (#8181) reads it.
pub(in crate::operation) fn settings_planned(params: &OpParams) -> bool {
    !picked(params) && trochoid_params(params, 1.0, 0.0, None, 0.0, 0.0, None).is_ok_and(|p| machining2d::trochoid_v2_settings(&p))
}

/// The machined area and the V2 path of one Trochoidal Slot job. `room` is
/// the picked slot; `region` gives the area after each refusal of the kind.
pub(in crate::operation::generate) fn plan_job(
    params: &OpParams,
    job: Job,
    room: Option<Result<SlotBound, GenError>>,
    region: impl FnOnce() -> Result<Region, GenError>,
) -> Result<(Region, Toolpath), GenError> {
    let OpParams::TrochoidalSlot { a, b, width, .. } = params else {
        return Err(GenError::Invalid("the V2 Trochoidal Slot planner was called for a different operation kind".to_string()));
    };
    if let Some(what) = common_refusal(0.0, job.framed, job.sketch, job.boundary, job.avoid, job.flat_end_mill) {
        return Err(refuse(what));
    }
    if picked(params) {
        return Err(refuse("does not plan start or exit picks yet"));
    }
    let p = trochoid_params(
        params,
        job.d,
        job.hl.clearance,
        job.hl.retract,
        req_z(job.hl.top, "Top of Part Z")?,
        req_z(job.hl.bottom, "Bottom of Part Z")?,
        job.links.approach.stock_top,
    )?;
    // #1503: a picked slot confines the cut, as on the old planner.
    if let Some(room) = room {
        let room = room?;
        room.judge(*a, *b, *width)?;
        if room.center_path().is_some() {
            return Err(refuse("plans a straight slot only, not a curved centerline"));
        }
    }
    let area = region()?;
    let mut path = machining2d::trochoid_v2(*a, *b, &p)?;
    path.notes.push(format!("{V2_EXPERIMENTAL} the path kernel planned this Trochoidal Slot; it can be shown and simulated, and it cannot be posted"));
    Ok((area, path))
}
