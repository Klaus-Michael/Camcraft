//! What the recipes of the V2 path planner share in this crate (#7786,
//! #7798): the named refusal, the stock that is never assumed cleared, and
//! the steps of the finish laps.
//! Provenance: our own design records `docs/decisions/7786-v2-pocket.md`
//! and `docs/decisions/7798-v2-adaptive.md`.

#[path = "v2_contact.rs"]
pub(super) mod contact;

use camcraft_pathkernel::ToolShape;
use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Exit, Heights, Proof};
use camcraft_pathkernel::finish::{Finish, FinishLap};
use camcraft_pathkernel::load::StockRead;
use camcraft_pathkernel::plan::{FinishRun, FinishStep, Step};
use camcraft_pathkernel::recipe_spiral::LapArcs;
use camcraft_pathkernel::{Loop, PlanePoint, Refusal};

use super::face::GenError;
use crate::geo2d::Point2;

/// The refusal of the operation `lead`.
pub(super) fn refused(lead: &str, what: &str) -> GenError {
    GenError::Invalid(format!("{lead} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// A kernel error as a refusal of the operation `lead`.
pub(super) fn named<T, E: std::fmt::Display>(lead: &str, r: Result<T, E>) -> Result<T, GenError> {
    r.map_err(|e| refused(lead, &format!("is refused: {e}")))
}

/// The material before each level is solid: the planner credits no cut of
/// an earlier operation, so it never reads a load low.
pub(super) struct Solid;

impl StockRead for Solid {
    fn material_at(&self, _: Point2) -> Option<bool> {
        Some(true)
    }

    /// Solid everywhere: no boundary loop, the cell centres read it (#4555).
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

pub(super) fn flat(lead: &str, pts: &[Point2]) -> Result<Vec<PlanePoint>, GenError> {
    pts.iter().map(|q| named(lead, PlanePoint::flat(*q))).collect()
}

/// The exit straight up from the end of a cut.
pub(super) fn exit_at(lead: &str, heights: Heights) -> Result<Exit, GenError> {
    named::<_, Refusal>(lead, Exit::new(None, heights.retract(), heights.top()))
}

fn finish_step(lead: &str, lap: &FinishLap, arcs: &LapArcs) -> Result<FinishStep, GenError> {
    let out = lap.lead_out().iter().map(|(q, z)| named(lead, PlanePoint::new(*q, *z))).collect::<Result<Vec<_>, _>>()?;
    named(
        lead,
        FinishStep::new(
            named(lead, FinishRun::new(flat(lead, lap.lead_in())?, arcs.lead_in.clone()))?,
            named(lead, FinishRun::new(flat(lead, lap.lap())?, arcs.lap.clone()))?,
            named(lead, FinishRun::new(out, arcs.lead_out.clone()))?,
        ),
    )
}

/// Each finish lap from a plunge in `cleared`, the area that the clearing
/// cuts cleared, with its exit.
#[allow(clippy::too_many_arguments)]
pub(super) fn finish_steps(
    lead: &str,
    steps: &mut Vec<Step>,
    finish: &Finish,
    arcs: &[LapArcs],
    cleared: &Area,
    heights: Heights,
    choice: &EntryChoice,
    tool: ToolShape,
) -> Result<(), GenError> {
    for (lap, arcs) in finish.laps.iter().zip(arcs) {
        let Some(at) = lap.plunge() else {
            return Err(refused(lead, "cannot start a finish lap in the area that the clearing cleared"));
        };
        let from = named(lead, PlanePoint::new(at, heights.start()))?;
        let to = named(lead, PlanePoint::flat(at))?;
        let entry = Entry::new(EntryKind::ClearedColumn, vec![from], vec![to], Proof::InColumn(cleared.clone()), choice, tool);
        steps.push(Step::Entry(named(lead, entry)?));
        steps.push(Step::Finish(finish_step(lead, lap, arcs)?));
        steps.push(Step::Exit(exit_at(lead, heights)?));
    }
    Ok(())
}
