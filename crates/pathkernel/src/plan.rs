//! The plan output of one level: a list of steps - cut, finish lap, link, entry, exit
//! (record "What phase 1 keeps open", point 5). The constructor checks the
//! step law as a transition table (see [`Plan::new`]).
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`).

use crate::entry::{Entry, Exit};
use crate::frame::unit;
use crate::guide::Curve;
use crate::link::Hop;
use crate::verdict::{Refusal, Stage};
use crate::Point2;

mod finish;

pub use finish::{BAD_FINISH_RUN, FINISH_LINE_NOT_FLAT, FINISH_RUNS_APART, FinishRun, FinishStep};

/// One cut along a curve, with an optional tool axis (none = the plane
/// normal of the recipe).
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    curve: Curve,
    axis: Option<[f64; 3]>,
}

/// Refusal reason: a tool axis that is not a finite unit vector.
pub const BAD_AXIS: &str = "the tool axis of a cut must be a finite unit vector";

impl Cut {
    pub fn new(curve: Curve, axis: Option<[f64; 3]>) -> Result<Self, Refusal> {
        if axis.is_some_and(|a| !unit(a)) {
            return Err(Refusal::new(Stage::Recipe, BAD_AXIS));
        }
        Ok(Self { curve, axis })
    }
    #[must_use]
    pub fn curve(&self) -> &Curve {
        &self.curve
    }
    #[must_use]
    pub fn axis(&self) -> Option<[f64; 3]> {
        self.axis
    }
    /// True when each point of the cut is at `depth` or deeper (within
    /// [`crate::KERNEL_TOL`]): the tool walked all of it at least as deep.
    #[must_use]
    pub fn all_at(&self, depth: f64) -> bool {
        self.curve.pts().iter().all(|q| q.depth() <= depth + crate::KERNEL_TOL)
    }
    /// The runs of the cut, in the plane, whose points are all at `depth`
    /// or deeper (#4556). A helix clears one pitch less each turn up, so
    /// its upper turns are no cleared ground for a move at its bottom. A
    /// run has two or more points. A segment with a shallower end is left
    /// out. A closed cut repeats its start.
    #[must_use]
    pub fn runs_at(&self, depth: f64) -> Vec<Vec<Point2>> {
        let pts = self.curve.pts();
        let close = if self.curve.closed() { pts.first() } else { None };
        let mut out: Vec<Vec<Point2>> = Vec::new();
        let mut run: Vec<Point2> = Vec::new();
        for q in pts.iter().chain(close) {
            if q.depth() <= depth + crate::KERNEL_TOL {
                run.push(q.at());
            } else if !run.is_empty() {
                let done = std::mem::take(&mut run);
                if done.len() >= 2 {
                    out.push(done);
                }
            }
        }
        if run.len() >= 2 {
            out.push(run);
        }
        out
    }
}

/// One step of a plan. A later phase adds a canned cycle with no path.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Step {
    Entry(Entry),
    Cut(Cut),
    /// One finish lap with its leads, as arcs (#7613). It takes the place of a cut in the step law.
    Finish(FinishStep),
    Link(Hop),
    Exit(Exit),
}

/// The checked steps of one level.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    steps: Vec<Step>,
}

/// Refusal reason: a cut with no entry or stay-down link just before it.
pub const CUT_WITHOUT_ENTRY: &str = "each cut must follow an entry or a stay-down link";
/// Refusal reason: a plan that does not end with an exit after its last cut.
pub const NO_EXIT: &str = "the last cut of a plan must be followed by an exit";
/// Refusal reason: a finish lap with no entry or stay-down link just before it.
pub const FINISH_WITHOUT_ENTRY: &str = "each finish lap must follow an entry or a stay-down link";
/// Refusal reason: a link that does not follow a cut.
pub const STRAY_LINK: &str = "a link must follow a cut";
/// Refusal reason: an entry while the tool is at depth after a cut, or two entries in a row.
pub const STRAY_ENTRY: &str = "an entry must start the plan, or follow an exit or a lift";
/// Refusal reason: an exit that does not follow a cut.
pub const STRAY_EXIT: &str = "an exit must follow a cut";
/// Refusal reason: a plan that ends after an entry, a stay-down link or a lift.
pub const DANGLING: &str = "a plan must not end after an entry or a link: a cut and an exit must follow";

/// Where the tool is between two steps.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    /// Above the material: the start, or after an exit.
    Clear,
    /// Above the material after a lift: an entry must follow.
    Lifted,
    /// At depth with a proof (after an entry or a stay-down link): one cut may follow.
    Ready,
    /// At depth at the end of a cut: a link or an exit must follow.
    CutEnd,
}

impl Plan {
    /// The checked steps. The transition table (any other step is refused):
    ///
    /// | at       | entry  | cut     | stay link | lift   | exit  |
    /// |----------|--------|---------|-----------|--------|-------|
    /// | clear    | ready  | -       | -         | -      | -     |
    /// | lifted   | ready  | -       | -         | -      | -     |
    /// | ready    | -      | cut end | -         | -      | -     |
    /// | cut end  | -      | -       | ready     | lifted | clear |
    ///
    /// A finish lap is a cut in this table (a lap, its leads included, is one
    /// step: it consumes the readiness and ends at depth). A cut consumes the
    /// readiness: each next cut needs its own entry or
    /// stay-down link. The plan ends clear. An empty plan is legal (nothing
    /// to cut at this level).
    pub fn new(steps: Vec<Step>) -> Result<Self, Refusal> {
        let mut at = At::Clear;
        for s in &steps {
            at = match (at, s) {
                (At::Clear | At::Lifted, Step::Entry(_)) => At::Ready,
                (_, Step::Entry(_)) => return Err(Refusal::new(Stage::Entry, STRAY_ENTRY)),
                (At::Ready, Step::Cut(_)) => At::CutEnd,
                (_, Step::Cut(_)) => return Err(Refusal::new(Stage::Entry, CUT_WITHOUT_ENTRY)),
                (At::Ready, Step::Finish(_)) => At::CutEnd,
                (_, Step::Finish(_)) => return Err(Refusal::new(Stage::Entry, FINISH_WITHOUT_ENTRY)),
                (At::CutEnd, Step::Link(Hop::Stay(_))) => At::Ready,
                (At::CutEnd, Step::Link(Hop::Lift(_))) => At::Lifted,
                (_, Step::Link(_)) => return Err(Refusal::new(Stage::Link, STRAY_LINK)),
                (At::CutEnd, Step::Exit(_)) => At::Clear,
                (_, Step::Exit(_)) => return Err(Refusal::new(Stage::Exit, STRAY_EXIT)),
            };
        }
        match at {
            At::Clear => Ok(Self { steps }),
            At::CutEnd => Err(Refusal::new(Stage::Exit, NO_EXIT)),
            At::Ready | At::Lifted => Err(Refusal::new(Stage::Exit, DANGLING)),
        }
    }
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}
