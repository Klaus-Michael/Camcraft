//! The finish step of a plan (#7613): one finish lap of the finish stage
//! (stage 7) with its lead in, its lap and its lead out, each run held as the
//! proved points and the arcs that the fit stage (stage 8) made of them.
//! Provenance: our own design record `docs/design/path-kernel-k0-rev3.md`
//! 4.5, 4.6 and 7.2, and `docs/decisions/7613-plan-finish-step.md`.

use crate::fit::FitArc;
use crate::frame::PlanePoint;
use crate::verdict::{Refusal, Stage};

/// Refusal reason: a finish run without two points and an arc, or whose arcs do not run from its first point to its last.
pub const BAD_FINISH_RUN: &str =
    "a finish run needs two points or more and arcs that run from its first point to its last, each from the end of the one before";
/// Refusal reason: finish runs that do not join: the lead in must end where the lap starts, and the lap where the lead out starts.
pub const FINISH_RUNS_APART: &str = "the lead in of a finish lap must end where the lap starts, and the lap must end where the lead out starts";

/// One run of a finish lap: the points that the stage proved (the chords),
/// and the arcs that replace them within the fit tolerance. A run keeps no
/// chord as a move: the converter writes each arc as one G2/G3 move.
#[derive(Clone, Debug, PartialEq)]
pub struct FinishRun {
    pts: Vec<PlanePoint>,
    arcs: Vec<FitArc>,
}

fn joins(a: &PlanePoint, b: &PlanePoint) -> bool {
    a.near(b)
}

impl FinishRun {
    /// Refused ([`BAD_FINISH_RUN`]) for fewer than two points, no arc, a
    /// first arc that does not start at the first point, a last arc that
    /// does not end at the last point, or two arcs that do not meet.
    pub fn new(pts: Vec<PlanePoint>, arcs: Vec<FitArc>) -> Result<Self, Refusal> {
        let bad = || Refusal::new(Stage::Finish, BAD_FINISH_RUN);
        let (Some(first), Some(last), Some(a0), Some(a1)) = (pts.first(), pts.last(), arcs.first(), arcs.last()) else {
            return Err(bad());
        };
        let start = |a: &FitArc| PlanePoint::new(a.from(), a.start_depth());
        let end = |a: &FitArc| PlanePoint::new(a.to(), a.end_depth());
        let ends = |a: &FitArc| Ok::<_, Refusal>((start(a)?, end(a)?));
        if pts.len() < 2 || !joins(first, &ends(a0)?.0) || !joins(last, &ends(a1)?.1) {
            return Err(bad());
        }
        for w in arcs.windows(2) {
            if !joins(&ends(&w[0])?.1, &ends(&w[1])?.0) {
                return Err(bad());
            }
        }
        Ok(Self { pts, arcs })
    }
    /// The proved points, in the order of motion.
    #[must_use]
    pub fn pts(&self) -> &[PlanePoint] {
        &self.pts
    }
    /// The arcs from the first point to the last.
    #[must_use]
    pub fn arcs(&self) -> &[FitArc] {
        &self.arcs
    }
    fn first(&self) -> Option<&PlanePoint> {
        self.pts.first()
    }
    fn last(&self) -> Option<&PlanePoint> {
        self.pts.last()
    }
}

/// One finish lap: its lead in, the lap and its lead out. The depth of a
/// point is above the plane of the level (the lead out rises by its lift).
#[derive(Clone, Debug, PartialEq)]
pub struct FinishStep {
    lead_in: FinishRun,
    lap: FinishRun,
    lead_out: FinishRun,
}

impl FinishStep {
    /// Refused ([`FINISH_RUNS_APART`]) when the runs do not join.
    pub fn new(lead_in: FinishRun, lap: FinishRun, lead_out: FinishRun) -> Result<Self, Refusal> {
        let ok = |a: &FinishRun, b: &FinishRun| matches!((a.last(), b.first()), (Some(x), Some(y)) if joins(x, y));
        if ok(&lead_in, &lap) && ok(&lap, &lead_out) { Ok(Self { lead_in, lap, lead_out }) } else { Err(Refusal::new(Stage::Finish, FINISH_RUNS_APART)) }
    }
    #[must_use]
    pub fn lead_in(&self) -> &FinishRun {
        &self.lead_in
    }
    #[must_use]
    pub fn lap(&self) -> &FinishRun {
        &self.lap
    }
    #[must_use]
    pub fn lead_out(&self) -> &FinishRun {
        &self.lead_out
    }
}
