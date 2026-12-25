//! Implements the hairpin turn of the edge-walking fronts (#4895 step b3, design `docs/design/path-kernel-k0-rev3.md` 4.3 and 7.3 row b3): each front branch is one stroke, cut along the front, a half circle turn-back to the front `d` behind, a return along that front, and a half circle into the next front. The geometry is the exact parallel curve of the shortest path map (the front `d` behind has the centres of the front, with the radii `d` smaller; Lee and Preparata 1984, Mitchell 1996) and a circle tangent to a circle; the numbers are `docs/decisions/4895-hairpin-shortening.md` and `4895-b3-hairpin.md`.
//!
//! - A stroke is pure in its inputs (the region, the distance field, the
//!   branch order, [`HairpinInput`]); nothing calls the stage yet.
//! - Climb is the direction of the sweep about the centres of the front
//!   (G3): the uncut side is on the right of the travel.
//! - The new material of each stroke is read over all its moves, with the
//!   strokes cut in front order; the list of the plan is not a cut order.
//!   Each stroke is read when it is made, and one more time against the paths
//!   of the final plan (`plan.rs`).
//! - A stroke is refused by name: [`HAIRPIN_NO_ROOM`], [`HAIRPIN_UNCUT`], [`HAIRPIN_LOAD`],
//!   [`HAIRPIN_AHEAD`], [`HAIRPIN_LEAVES`], [`HAIRPIN_DIRECTION`] and [`BAD_HAIRPIN_INPUT`].

mod check;
mod fit;
mod load;
mod path;
mod plan;

pub use plan::HairpinPlan;

use crate::distance::DistanceField;
use crate::order::BranchOrder;
use crate::region::KernelRegion;
use crate::verdict::{Note, Refusal, Stage, Verdict};
use crate::{Point2, finite};
use path::Run;

/// Refusal reason: no turn-back of the list fits the stroke.
pub const HAIRPIN_NO_ROOM: &str = "no turn-back of the list fits this stroke: the passage is narrower than the smallest hairpin";
/// Refusal reason: a move of the stroke is ahead of its front.
pub const HAIRPIN_AHEAD: &str = "a move of the hairpin stroke is ahead of its front (g above rho plus the tolerance): it would cut more than the step";
/// Refusal reason: a move of the stroke leaves the clearing region.
pub const HAIRPIN_LEAVES: &str = "a move of the hairpin stroke leaves the clearing region";
/// Refusal reason: the longest cut that fits leaves more of the front uncut than the limit.
pub const HAIRPIN_UNCUT: &str = "the hairpin stroke leaves too much of its front uncut: the cut that fits is shorter than the front by more than the limit";
/// Refusal reason: a move of the stroke is farther than the depth limit from each path cut before it.
pub const HAIRPIN_LOAD: &str = "a move of the hairpin stroke takes more new material than the depth limit: it is too far from each path that is cut before it";
/// Refusal reason: the pieces of a branch do not all turn the same way.
pub const HAIRPIN_DIRECTION: &str = "the pieces of a front branch do not all turn the same way: no climb direction can be told";
/// Refusal reason: an input of the stage that is not valid.
pub const BAD_HAIRPIN_INPUT: &str = "the hairpin stage needs a step and a tolerance that are positive finite numbers below 1e12 mm with the tolerance below the step, and an order that is the order of this field";

/// The step (mm) of control 4, for which the turn-back numbers are given (design 3.2, Q5).
pub const BASE_STEP: f64 = 1.6;
/// The turn-back diameters (mm) at [`BASE_STEP`]: the default 5.0 and the shortened list 4.0, 3.2, 2.4 (design 4.3, `4895-hairpin-shortening.md`).
pub const DIAMETERS: [f64; 4] = [5.0, 4.0, 3.2, 2.4];
/// The wall stop (mm) at [`BASE_STEP`]: the tool centre at the end of a return is this far from the clearing boundary (design 4.3, Q6).
pub const WALL_STOP: f64 = 3.3;

/// The recipe numbers of the stage (3.2): the step and the tolerance of g; the turn-back numbers scale with `step / 1.6` (Q5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairpinInput {
    step: f64,
    tol: f64,
}

impl HairpinInput {
    /// Refused ([`BAD_HAIRPIN_INPUT`]) for a step or a tolerance that is not a positive finite number below 1e12 mm, or a tolerance not below the step.
    pub fn new(step: f64, tol: f64) -> Result<Self, Refusal> {
        let ok = finite(&[step, tol]) && step > 0.0 && step < 1.0e12 && tol > 0.0 && tol < step;
        if !ok {
            return Err(Refusal::new(Stage::Hairpin, BAD_HAIRPIN_INPUT));
        }
        Ok(Self { step, tol })
    }
    #[must_use]
    pub fn step(&self) -> f64 {
        self.step
    }
    #[must_use]
    pub fn tol(&self) -> f64 {
        self.tol
    }
    /// The turn-back diameters in the order of the list, scaled with the step.
    #[must_use]
    pub fn diameters(&self) -> [f64; 4] {
        DIAMETERS.map(|d| d * self.step / BASE_STEP)
    }
    /// The most length (mm) of a front branch that its stroke may leave uncut (before the start of the cut and after its end): four wall stops, 13.2 mm at the step 1.6 (a number of this stage, `docs/decisions/4895-b3-hairpin.md` question 7). More is refused ([`HAIRPIN_UNCUT`]).
    #[must_use]
    pub fn uncut_limit(&self) -> f64 {
        4.0 * self.wall_stop()
    }
    /// The most radial depth (mm) of new material at a point of a cut or a return: 1.25 steps, 2.0 mm at the step 1.6 (`docs/decisions/4895-b3-hairpin.md` question 9). More is refused ([`HAIRPIN_LOAD`]).
    #[must_use]
    pub fn depth_limit(&self) -> f64 {
        1.25 * self.step
    }
    /// The same for a turn and a biarc, the half circles: 2 steps, 3.2 mm at the step 1.6 (they go farther from the paths before them than a cut by their shape; question 9).
    #[must_use]
    pub fn turn_depth_limit(&self) -> f64 {
        2.0 * self.step
    }
    /// The wall stop, scaled with the step.
    #[must_use]
    pub fn wall_stop(&self) -> f64 {
        WALL_STOP * self.step / BASE_STEP
    }
}

/// An arc of a move: the angles are radians from +X; a positive sweep is counter-clockwise (G3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc2 {
    centre: Point2,
    radius: f64,
    start: f64,
    sweep: f64,
}

impl Arc2 {
    pub(crate) fn new(centre: Point2, radius: f64, start: f64, sweep: f64) -> Self {
        Self { centre, radius, start, sweep }
    }
    #[must_use]
    pub fn centre(&self) -> Point2 {
        self.centre
    }
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }
    #[must_use]
    pub fn start(&self) -> f64 {
        self.start
    }
    #[must_use]
    pub fn sweep(&self) -> f64 {
        self.sweep
    }
    /// The length of the arc.
    #[must_use]
    pub fn len(&self) -> f64 {
        self.radius * self.sweep.abs()
    }
    /// The point at the share `t` (0 at the start, 1 at the end).
    #[must_use]
    pub fn point(&self, t: f64) -> Point2 {
        let a = self.start + t * self.sweep;
        Point2::new(self.centre.x + self.radius * a.cos(), self.centre.y + self.radius * a.sin())
    }
    /// The arc run backward.
    #[must_use]
    pub(crate) fn reversed(self) -> Self {
        Self { start: self.start + self.sweep, sweep: -self.sweep, ..self }
    }
}

/// What a move does in the stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    /// Along the front g = rho.
    Cut,
    /// The half circle that turns back.
    Turn,
    /// Along the front `d` behind, the other way.
    Return,
    /// The half circle (a biarc of two equal arcs) into the next front.
    Biarc,
}

/// The feed class of a move (design 4.3, Q7): a later 2D corner rule reads it and moves no geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feed {
    Cut,
    Turn,
    Corner,
}

/// One move of a stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    kind: MoveKind,
    feed: Feed,
    arc: Arc2,
}

impl Move {
    pub(crate) fn new(kind: MoveKind, arc: Arc2) -> Self {
        let feed = match kind {
            MoveKind::Cut | MoveKind::Return => Feed::Cut,
            MoveKind::Turn => Feed::Turn,
            MoveKind::Biarc => Feed::Corner,
        };
        Self { kind, feed, arc }
    }
    #[must_use]
    pub fn kind(&self) -> MoveKind {
        self.kind
    }
    #[must_use]
    pub fn feed(&self) -> Feed {
        self.feed
    }
    #[must_use]
    pub fn arc(&self) -> &Arc2 {
        &self.arc
    }
}

/// One stroke: the front, the branch of the field, its rank in the order (A = 0), the turn-back diameter used, the moves in cut order, and the branch of the next front that the biarc joins.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    front: usize,
    branch: usize,
    rank: usize,
    rho: f64,
    diameter: f64,
    moves: Vec<Move>,
    join: Option<(usize, usize)>,
}

impl Stroke {
    #[must_use]
    pub fn front(&self) -> usize {
        self.front
    }
    #[must_use]
    pub fn branch(&self) -> usize {
        self.branch
    }
    #[must_use]
    pub fn rank(&self) -> usize {
        self.rank
    }
    /// The front value g = rho of the stroke.
    #[must_use]
    pub fn rho(&self) -> f64 {
        self.rho
    }
    /// The turn-back diameter used.
    #[must_use]
    pub fn diameter(&self) -> f64 {
        self.diameter
    }
    #[must_use]
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }
    /// The front and the branch of the next front that the biarc ends on; none when the stroke ends with its return.
    #[must_use]
    pub fn join(&self) -> Option<(usize, usize)> {
        self.join
    }
}

fn order_matches(field: &DistanceField, order: &BranchOrder) -> bool {
    let (ff, of) = (field.fronts(), order.fronts());
    ff.len() == of.len()
        && ff.iter().zip(of).all(|(f, o)| {
            o.ranked().len() == f.branches().len() && o.ranked().iter().all(|r| r.branch() < f.branches().len()) && (o.rho() - f.rho()).abs() <= 1e-9
        })
}

/// The hairpin stage (3h): pure in its inputs. One stroke for each branch of each front; the stroke of a front follows the stroke of the front before it where the biarc lands on it, so that its cut starts there. A shortened turn-back gives one note.
pub fn hairpin(r: &KernelRegion, field: &DistanceField, order: &BranchOrder, input: &HairpinInput) -> Result<Verdict<HairpinPlan>, Refusal> {
    let p = r.planar().ok_or_else(|| Refusal::new(Stage::Hairpin, BAD_HAIRPIN_INPUT))?;
    if !order_matches(field, order) {
        return Err(Refusal::new(Stage::Hairpin, BAD_HAIRPIN_INPUT));
    }
    let runs: Vec<Vec<Run>> = field.fronts().iter().map(|f| f.branches().iter().map(Run::new).collect::<Result<Vec<_>, _>>()).collect::<Result<_, _>>()?;
    let ctx = fit::Ctx::new(p.center(), field, input);
    let mut starts: std::collections::HashMap<(usize, usize), (f64, usize)> = std::collections::HashMap::new();
    let (mut strokes, mut notes): (Vec<Stroke>, Vec<Note>) = (Vec::new(), Vec::new());
    for (k, front) in field.fronts().iter().enumerate() {
        let next = field.fronts().get(k + 1).map(|f| (f.rho(), runs.get(k + 1).map_or(&[][..], Vec::as_slice)));
        let Some(ranked) = order.fronts().get(k).map(|o| o.ranked()) else { continue };
        for (rank, rb) in ranked.iter().enumerate() {
            let j = rb.branch();
            let Some(run) = runs.get(k).and_then(|v| v.get(j)) else { continue };
            let (s0, from) = starts.remove(&(k, j)).map_or((0.0, None), |(s, i)| (s, Some(i)));
            let job = fit::Job { run, rho: front.rho(), next, s0, front: k };
            let mut result = fit::stroke(&ctx, job, &strokes);
            // The biarc of the stroke before landed where this branch has no room left for a cut (the branches of the fronts change at the island): this stroke starts at the start of its branch, and the stroke before ends with its return.
            if let (Err(e), Some(i)) = (&result, from)
                && [HAIRPIN_NO_ROOM, HAIRPIN_UNCUT, HAIRPIN_LOAD].contains(&e.reason())
            {
                result = retry(&mut strokes, i, |before| fit::stroke(&ctx, fit::Job { s0: 0.0, ..job }, before));
                if result.is_ok() {
                    notes.push(Note::new(
                        Stage::Hairpin,
                        format!("front {k} branch {j}: the biarc of the stroke before lands where no cut fits, so it is dropped"),
                    )?);
                }
            }
            let done = result?;
            let join = done.join.map(|(nb, s)| (k + 1, nb, s));
            if let Some((nk, nb, s)) = join {
                starts.insert((nk, nb), (s, strokes.len()));
            }
            if done.diameter < input.diameters()[0] {
                let at: Point2 = done.at;
                notes.push(Note::new(
                    Stage::Hairpin,
                    format!("front {k} branch {j}: shortened turn-back, diameter {:.3} of the list at ({:.3}, {:.3})", done.diameter, at.x, at.y),
                )?);
            }
            strokes.push(Stroke {
                front: k,
                branch: j,
                rank,
                rho: front.rho(),
                diameter: done.diameter,
                moves: done.moves,
                join: join.map(|(nk, nb, _)| (nk, nb)),
            });
        }
    }
    Ok(Verdict::Done { out: HairpinPlan::checked(strokes, input)?, fallbacks: Vec::new(), notes })
}

/// The second fit of a stroke that follows the stroke `prev`. `fit` gets only the list without the biarc of `prev`: the strokes are borrowed here, so it cannot read the stored ones (#7990). When the fit passes, the list that it read is the list that stays; when it is refused, nothing changes.
fn retry(strokes: &mut Vec<Stroke>, prev: usize, fit: impl FnOnce(&[Stroke]) -> Result<fit::Done, Refusal>) -> Result<fit::Done, Refusal> {
    let mut view = strokes_for_retry(strokes, prev);
    let done = fit(&view)?;
    if let Some(stroke) = view.get_mut(prev) {
        stroke.join = None;
    }
    *strokes = view;
    Ok(done)
}

/// The strokes the retry passes to the new-material reading of the stroke after `prev`. That stroke loses its last move when the move is a biarc: the retry drops the biarc when it succeeds, so the reading must not count a path the plan will not keep (#7939). The stored strokes are unchanged.
fn strokes_for_retry(strokes: &[Stroke], prev: usize) -> Vec<Stroke> {
    let mut view = strokes.to_vec();
    if let Some(stroke) = view.get_mut(prev)
        && stroke.moves.last().is_some_and(|m| m.kind == MoveKind::Biarc)
    {
        stroke.moves.pop();
    }
    view
}
