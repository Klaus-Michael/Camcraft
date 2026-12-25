//! The one dispatch point of the V2 path planner (#7754): a job whose
//! effective engine is v2 sends a phase-1 kind here, never to the old
//! planners. 2D Contour (#7774), 2D Pocket (#7786), 2D Adaptive (#7798), 2D Offset (#4884), Trochoidal Slot (#4897), Face (#4885) and
//! Circular (#4888) have a v2 path; each other kind is refused by name.
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`)
//! "The one switch"; issue #7754.

use camcraft_motion::pathkernel::PlannerEngine;

pub(in crate::operation) mod circular;
pub(super) mod contour;
pub(super) mod face;
pub(in crate::operation) mod pocket;
pub(in crate::operation) mod trochoid;

use super::run_job::pocket_reach;
use super::*;

/// The phase-1 kinds, one variant each. A later slice gives a variant its
/// own arm in [`plan`]; 2D Contour (#7774), 2D Pocket (#7786), 2D Adaptive (#7798) and 2D Offset (#4884) have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V2Kind {
    Face,
    Contour,
    Pocket,
    Adaptive2D,
    Offset2D,
    Engrave,
    VCarve,
    Chamfer2D,
    Circular,
    Slot,
    TrochoidalSlot,
    Trace,
    SlotUndercut,
    Thread,
    Bore,
    Pocket3D,
}

impl V2Kind {
    /// The variant has its V2 arm in [`plan`]; each other one is refused by
    /// name. The kinds with an arm are `V2_PLANNED`, which the stamp reads
    /// (#8181); a unit test holds the two equal.
    const fn has_arm(self) -> bool {
        match self {
            Self::Contour | Self::Pocket | Self::Adaptive2D | Self::Offset2D | Self::TrochoidalSlot | Self::Face | Self::Circular => true,
            Self::Engrave
            | Self::VCarve
            | Self::Chamfer2D
            | Self::Slot
            | Self::Trace
            | Self::SlotUndercut
            | Self::Thread
            | Self::Bore
            | Self::Pocket3D => false,
        }
    }

    fn of(kind: OpType) -> Option<Self> {
        Some(match kind {
            OpType::Face => Self::Face,
            OpType::Contour => Self::Contour,
            OpType::Pocket => Self::Pocket,
            OpType::Adaptive2D => Self::Adaptive2D,
            OpType::Offset2D => Self::Offset2D,
            OpType::Engrave => Self::Engrave,
            OpType::VCarve => Self::VCarve,
            OpType::Chamfer2D => Self::Chamfer2D,
            OpType::Circular => Self::Circular,
            OpType::Slot => Self::Slot,
            OpType::TrochoidalSlot => Self::TrochoidalSlot,
            OpType::Trace => Self::Trace,
            OpType::SlotUndercut => Self::SlotUndercut,
            OpType::Thread => Self::Thread,
            OpType::Bore => Self::Bore,
            OpType::Pocket3D => Self::Pocket3D,
            _ => return None,
        })
    }
}

/// Run `job` on the planner it carries. A kind outside phase 1 keeps its
/// own planner under either engine. A v2 arm that returns a 3D Pocket
/// path must pass it through the reach judge, as the old side does.
pub(super) fn dispatch(job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let kind = job.params.kind();
    if job.planner.engine() == PlannerEngine::New && PHASE1_KINDS.contains(&kind) {
        return plan(job, kind);
    }
    // #5628: where the depth rule cannot prove the reach, the finished
    // path is judged against the part, and refused if it touches.
    let judge = pocket_reach(&job)?;
    let (path, warns) = run_job_arms(job)?;
    let path = match judge {
        Some(j) => j.judge(path)?,
        None => path,
    };
    Ok((path, warns))
}

/// The v2 side: a path, or a refusal. No arm calls an old planner.
fn plan(job: GenJob, kind: OpType) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let planner = job.planner.planner;
    let not_yet = || match planner.check(kind) {
        Err(e) => Err(e),
        // Unreachable while `check` refuses every phase-1 kind under v2.
        Ok(()) => Err(GenError::Invalid(format!("internal: the v2 path planner has no path for {kind}"))),
    };
    match V2Kind::of(kind) {
        // #7774: the Contour arm of `run_job_arms` reads the engine and
        // plans with `contour`, so that each verification of the old
        // path runs on the V2 path too. It calls no old planner.
        // #7786, #7798, #4884: so do the Pocket, Adaptive and Offset arms, with `pocket`,
        // the Trochoidal Slot arm (#4897), with `trochoid`, the Face arm (#4885), with `face`, and the Circular arm (#4888), with `circular`.
        // Each of these arms (`OpParams::<Kind> .. if planner.engine() == New`) joins the checks of the old arms after the match.
        Some(v) if v.has_arm() => run_job_arms(job),
        // A kind added to `PHASE1_KINDS` alone is refused too.
        Some(_) | None => not_yet(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_phase_1_kind_has_its_own_v2_variant() {
        let variants: Vec<V2Kind> = PHASE1_KINDS.iter().filter_map(|&k| V2Kind::of(k)).collect();
        assert_eq!(variants.len(), PHASE1_KINDS.len());
        assert!(variants.iter().enumerate().all(|(i, v)| !variants[..i].contains(v)));
        assert_eq!(V2Kind::of(OpType::Drill), None);
    }

    /// #8181: the kinds that the stamp marks as planned by V2 are the
    /// phase-1 kinds with a V2 arm, no more and no fewer.
    #[test]
    fn v2_planned_is_the_kinds_with_a_v2_arm() {
        use crate::operation::planner_choice::V2_PLANNED;
        assert!(V2_PLANNED.iter().all(|k| PHASE1_KINDS.contains(k)));
        for k in PHASE1_KINDS {
            assert_eq!(V2_PLANNED.contains(&k), V2Kind::of(k).is_some_and(V2Kind::has_arm), "{k}");
        }
    }
}
