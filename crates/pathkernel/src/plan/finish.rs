//! The finish step of a plan (#7613): one finish lap of the finish stage
//! (stage 7) with its lead in, its lap and its lead out, each run held as the
//! proved points and the arcs (and, #7800, the line parts of a straight
//! run) that the fit stage (stage 8) made of them.
//! Provenance: our own design record `docs/design/path-kernel-k0-rev3.md`
//! 4.5, 4.6 and 7.2, and `docs/decisions/7613-plan-finish-step.md`.

use crate::fit::{FitArc, FitPart};
use crate::frame::PlanePoint;
use crate::verdict::{Refusal, Stage};

/// Refusal reason: a finish run without two points and a part, or whose parts do not run from its first point to its last.
pub const BAD_FINISH_RUN: &str =
    "a finish run needs two points or more and parts (arcs or lines) that run from its first point to its last, each from the end of the one before";
/// Refusal reason: a line part in a finish run whose points are not all at one depth (#7800).
pub const FINISH_LINE_NOT_FLAT: &str = "a finish run with a line part must be flat: each of its points at one depth";
/// Refusal reason: finish runs that do not join: the lead in must end where the lap starts, and the lap where the lead out starts.
pub const FINISH_RUNS_APART: &str = "the lead in of a finish lap must end where the lap starts, and the lap must end where the lead out starts";

/// One run of a finish lap: the points that the stage proved (the chords),
/// and the parts that replace them within the fit tolerance: an arc that
/// the converter writes as one G2/G3 move, or (#7800) a line part of an
/// exactly straight run (`fit::fit_lap`), written as one G1 move. A run
/// keeps no chord of a round run as a move.
#[derive(Clone, Debug, PartialEq)]
pub struct FinishRun {
    pts: Vec<PlanePoint>,
    parts: Vec<FitPart>,
}

fn joins(a: &PlanePoint, b: &PlanePoint) -> bool {
    a.near(b)
}

impl FinishRun {
    /// A run of arcs only. Refused ([`BAD_FINISH_RUN`]) for fewer than two
    /// points, no arc, a first arc that does not start at the first point, a
    /// last arc that does not end at the last point, or two arcs that do not
    /// meet.
    pub fn new(pts: Vec<PlanePoint>, arcs: Vec<FitArc>) -> Result<Self, Refusal> {
        Self::with_parts(pts, arcs.into_iter().map(FitPart::Arc).collect())
    }

    /// A run of fit parts (#7800), with the checks of [`FinishRun::new`]. A
    /// line part has no depth of its own: a run with a line part is flat
    /// (each point at the depth of the first), else it is refused
    /// ([`FINISH_LINE_NOT_FLAT`]); its line parts are at that depth.
    pub fn with_parts(pts: Vec<PlanePoint>, parts: Vec<FitPart>) -> Result<Self, Refusal> {
        let bad = || Refusal::new(Stage::Finish, BAD_FINISH_RUN);
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            return Err(bad());
        };
        if pts.len() < 2 || parts.is_empty() {
            return Err(bad());
        }
        let flat = first.depth();
        if parts.iter().any(FitPart::is_line) && pts.iter().any(|p| (p.depth() - flat).abs() > crate::KERNEL_TOL) {
            return Err(Refusal::new(Stage::Finish, FINISH_LINE_NOT_FLAT));
        }
        let ends = |a: &FitPart| -> Result<(PlanePoint, PlanePoint), Refusal> {
            match *a {
                FitPart::Arc(a) => Ok((PlanePoint::new(a.from(), a.start_depth())?, PlanePoint::new(a.to(), a.end_depth())?)),
                FitPart::Line(from, to) => Ok((PlanePoint::new(from, flat)?, PlanePoint::new(to, flat)?)),
            }
        };
        let (Some(p0), Some(p1)) = (parts.first(), parts.last()) else {
            return Err(bad());
        };
        if !joins(first, &ends(p0)?.0) || !joins(last, &ends(p1)?.1) {
            return Err(bad());
        }
        for w in parts.windows(2) {
            if !joins(&ends(&w[0])?.1, &ends(&w[1])?.0) {
                return Err(bad());
            }
        }
        Ok(Self { pts, parts })
    }
    /// The proved points, in the order of motion.
    #[must_use]
    pub fn pts(&self) -> &[PlanePoint] {
        &self.pts
    }
    /// The parts from the first point to the last.
    #[must_use]
    pub fn parts(&self) -> &[FitPart] {
        &self.parts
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
