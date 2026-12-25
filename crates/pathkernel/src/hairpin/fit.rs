//! The fit of one stroke (#4895 step b3, design 4.3 "One stroke, in order" and "The shortening rule"): the cut, the half circle turn-back, the return and the half circle into the next front, for the first diameter of the list that fits.
//!
//! - The turn-back is the circle tangent to the front at the end of the cut, on the side of the centre of the front; its half circle ends on the front `d` behind, heading back.
//! - The return runs on the front `d` behind and ends at the last sample of a grid of [`GRID`] mm that is at least the wall stop from the clearing boundary (Q6).
//! - The biarc is the half circle of radius `(d + step) / 2` from the end of the return: it is tangent to the return and, because the front `d + step` ahead of the return has the same centres, to the next front where it ends (two equal arcs; the join is their common end).
use super::check::{self, Found};
use super::load;
use super::path::Run;
use super::{Arc2, HAIRPIN_AHEAD, HAIRPIN_LEAVES, HAIRPIN_NO_ROOM, HAIRPIN_UNCUT, HairpinInput, Move, MoveKind, Stroke};
use crate::distance::DistanceField;
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, Point2, Region, to_loops};
use std::f64::consts::PI;

/// The grid (mm) along the front on which the end of the cut and the end of the return are placed.
const GRID: f64 = 0.2;
/// The least radius (mm) of the front behind: a smaller one has no parallel curve here.
const LEAST: f64 = 1.0e-3;

pub(super) struct Ctx<'a> {
    area: &'a Region,
    field: &'a DistanceField,
    input: &'a HairpinInput,
}

impl<'a> Ctx<'a> {
    pub(super) fn new(area: &'a Region, field: &'a DistanceField, input: &'a HairpinInput) -> Self {
        Self { area, field, input }
    }
}

/// One stroke to fit: the branch, the value of its front, the next front (its value and its branches) the length at which the cut starts and the index of the front.
#[derive(Clone, Copy)]
pub(super) struct Job<'a> {
    pub(super) run: &'a Run,
    pub(super) rho: f64,
    pub(super) next: Option<(f64, &'a [Run])>,
    pub(super) s0: f64,
    pub(super) front: usize,
}

/// One fitted stroke: the diameter used, the moves, where the biarc lands (the branch of the next front and the length there) and the start of the turn.
pub(super) struct Done {
    pub(super) diameter: f64,
    pub(super) moves: Vec<Move>,
    pub(super) join: Option<(usize, f64)>,
    pub(super) at: Point2,
}

fn dir(a: f64) -> (f64, f64) {
    (a.cos(), a.sin())
}

/// For each sample of the grid along the whole branch: free (the front `d` behind has a radius above [`LEAST`] and is at least `stop` from the walls), not free, or none (no front behind). The samples before the start `s0` of the cut are free to the return too: the return runs on the front behind, over material that the stroke before cut already (a bound at `s0` stops each return at the start of its own cut, and the cuts get shorter from front to front: PR #7639 review, finding 1).
fn frees(ctx: &Ctx, run: &Run, d: f64, stop: f64) -> Vec<Option<bool>> {
    let top = (run.total() / GRID).floor() as usize;
    (0..=top).map(|i| run.behind(i as f64 * GRID, d, LEAST).map(|q| to_loops(q, ctx.area.loops()) >= stop)).collect()
}

/// The grid index at which the return ends when the turn-back ends at the length `s_e`: scan down from `s_e`; skip the samples that are too near a wall (the turn is at a wall), then go on while the samples are free. None when no sample is free.
fn end_index(free: &[Option<bool>], s_e: f64) -> Option<usize> {
    let top = ((s_e - GRID * 0.5) / GRID).floor();
    if top < 0.0 {
        return None;
    }
    let mut found: Option<usize> = None;
    for i in (0..=(top as usize).min(free.len().saturating_sub(1))).rev() {
        match free.get(i).copied().flatten() {
            Some(true) => found = Some(i),
            Some(false) if found.is_some() => break,
            Some(false) => {}
            None => break,
        }
    }
    found
}

/// The biarc from the end of the return `e` (at the length `s_i`): the half circle of radius `(d + step) / 2`.
fn biarc(run: &Run, s_i: f64, d: f64, step: f64) -> Option<Arc2> {
    let (c, ang) = run.frame(s_i)?;
    let r = run.radius(s_i)? - d;
    let rho = (d + step) / 2.0;
    let (ux, uy) = dir(ang);
    let e = Point2::new(c.x + r * ux, c.y + r * uy);
    Some(Arc2::new(Point2::new(e.x + rho * ux, e.y + rho * uy), rho, ang + PI, PI))
}

fn refuse(f: Found) -> Refusal {
    match f {
        Found::Leaves(q) => Refusal::new(Stage::Hairpin, HAIRPIN_LEAVES).at(q),
        Found::Ahead(q) => Refusal::new(Stage::Hairpin, HAIRPIN_AHEAD).at(q),
    }
}

/// One candidate: the turn-back ends at the length `s_e` with the diameter `d`.
fn candidate(ctx: &Ctx, job: Job, free: &[Option<bool>], s_e: f64, d: f64) -> Result<Option<Done>, Refusal> {
    let Job { run, rho, next, s0, .. } = job;
    let (tol, step) = (ctx.input.tol(), ctx.input.step());
    let (Some(i), Some((c, ang)), Some(r)) = (end_index(free, s_e), run.frame(s_e), run.radius(s_e)) else { return Ok(None) };
    if r - d <= LEAST {
        return Ok(None);
    }
    let (ux, uy) = dir(ang);
    let turn = Arc2::new(Point2::new(c.x + (r - d / 2.0) * ux, c.y + (r - d / 2.0) * uy), d / 2.0, ang, PI);
    if check::arc(ctx.area, ctx.field, &turn, rho, tol).is_some() {
        return Ok(None);
    }
    // The end of the return: the farthest free sample `i`, or the next free one toward the turn while the biarc does not fit (a wall that is not square to the front is nearer to the biarc than to its start).
    let top = (((s_e - GRID * 0.5) / GRID).floor() as usize).min(free.len().saturating_sub(1));
    let mut chosen = None;
    for k in (i..=top).filter(|k| free.get(*k).copied().flatten() == Some(true)) {
        let Some((rho_next, _)) = next else {
            chosen = Some((k, None));
            break;
        };
        let Some(b) = biarc(run, k as f64 * GRID, d, step) else { continue };
        let end = b.point(1.0);
        if ctx.field.g(end).is_some_and(|g| g > rho_next + tol) {
            return Err(refuse(Found::Ahead(end)));
        }
        if check::arc(ctx.area, ctx.field, &b, rho_next, tol).is_none() {
            chosen = Some((k, Some(b)));
            break;
        }
    }
    let Some((k, b)) = chosen else { return Ok(None) };
    let s_i = k as f64 * GRID;
    let (Some(cut), Some(back)) = (run.slice(s0, s_e, 0.0, 0.0), run.slice(s_i, s_e, d, LEAST)) else { return Ok(None) };
    let mut moves: Vec<Move> = cut.into_iter().map(|a| Move::new(MoveKind::Cut, a)).collect();
    moves.push(Move::new(MoveKind::Turn, turn));
    moves.extend(back.into_iter().rev().map(|a| Move::new(MoveKind::Return, a.reversed())));
    let mut join = None;
    if let (Some((_, runs)), Some(b)) = (next, b) {
        let end = b.point(1.0);
        join = runs.iter().enumerate().find_map(|(j, nr)| nr.find(end, KERNEL_TOL).map(|s| (j, s)));
        if join.is_some() {
            moves.push(Move::new(MoveKind::Biarc, b));
        }
    }
    let (rho_next, _) = next.unwrap_or((rho, &[]));
    if let Some(f) = check::moves(ctx.area, ctx.field, &moves, rho, rho_next, tol) {
        return Err(refuse(f));
    }
    Ok(Some(Done { diameter: d, moves, join, at: turn.point(0.0) }))
}

/// The stroke of one branch, cut from the length `s0`: the first diameter of the list with the first (longest) cut that fits. Refused ([`HAIRPIN_NO_ROOM`]) when none fits, and ([`HAIRPIN_UNCUT`]) when the longest that fits leaves more than the limit of the front uncut, or ([`super::HAIRPIN_LOAD`]) takes more new material than the depth limit over the strokes `before`.
pub(super) fn stroke(ctx: &Ctx, job: Job, before: &[Stroke]) -> Result<Done, Refusal> {
    let Job { run, rho, s0, front, .. } = job;
    let total = run.total();
    // The front itself: inside the region, and g = rho on each point (design 4.2 invariant, 4.3 invariant).
    for a in run.slice(0.0, total, 0.0, 0.0).unwrap_or_default() {
        if let Some(f) = check::arc(ctx.area, ctx.field, &a, rho, ctx.input.tol()) {
            return Err(refuse(f));
        }
    }
    let limit = ctx.input.uncut_limit();
    let (mut over, mut loaded) = (false, None);
    for d in ctx.input.diameters() {
        let free = frees(ctx, run, d, ctx.input.wall_stop());
        let top = (total / GRID).floor() as usize;
        let ends = std::iter::once(total).chain((0..=top).rev().map(|i| i as f64 * GRID).filter(|s| *s < total - 1.0e-9));
        for s_e in ends {
            if s_e - s0 < GRID {
                break;
            }
            let Some(done) = candidate(ctx, job, &free, s_e, d)? else { continue };
            // The length of the front that the first cut that fits does not reach: before its start (where the biarc before landed) and after its end. A shorter cut is worse, so this diameter is over; the next one may cut farther.
            let uncut = s0 + (total - s_e);
            if uncut > limit {
                over = true;
                break;
            }
            if let Some(q) = load::over(before, front, &done.moves, ctx.input) {
                loaded = Some(q);
                break;
            }
            return Ok(done);
        }
    }
    let at = run.behind(total, 0.0, -1.0).unwrap_or(Point2::new(0.0, 0.0));
    if let Some(q) = loaded {
        return Err(load::refusal(q));
    }
    if over {
        return Err(Refusal::new(Stage::Hairpin, HAIRPIN_UNCUT).at(at).fix("take a smaller step, or plan the narrow part with another strategy"));
    }
    Err(Refusal::new(Stage::Hairpin, HAIRPIN_NO_ROOM).at(at).fix("take a smaller step, or plan the narrow part with another strategy"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distance::{DistInput, distance_field};
    use crate::entry::{EntryChoice, EntryKind, MaterialChoice, seed};
    use crate::{Bounds, MaterialSide, Selection, ToolShape, WorkPlane, region};

    /// The front 12 of a round pocket R25, cut from the length `s0`: what is before the start stays uncut.
    fn from(s0: f64) -> Result<(), &'static str> {
        let circle: Vec<Point2> = (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect();
        let bounds = Bounds::new(None, Region::empty(), 0.0, -10.0).unwrap();
        let sel = Selection::face(circle, vec![]).unwrap();
        let r = region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), ToolShape::disc(4.0, 0.0, false, 20.0).unwrap(), 0.2).unwrap();
        let e = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
        let s = seed(&r, &e.with_pick(Point2::new(0.0, 0.0)).unwrap()).unwrap();
        let field = distance_field(&r, &s, &DistInput::new(1.6, 12.0, 0.001).unwrap()).unwrap().out().unwrap().clone();
        let run = Run::new(&field.fronts()[0].branches()[0]).unwrap();
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        let ctx = Ctx::new(r.planar().unwrap().center(), &field, &input);
        stroke(&ctx, Job { run: &run, rho: 12.0, next: None, s0, front: 0 }, &[]).map(|_| ()).map_err(|e| e.reason())
    }

    #[test]
    fn a_stroke_that_leaves_more_than_the_limit_of_its_front_uncut_is_refused_by_name() {
        assert_eq!(from(12.0), Ok(()));
        assert_eq!(from(14.0), Err(HAIRPIN_UNCUT));
    }
}
