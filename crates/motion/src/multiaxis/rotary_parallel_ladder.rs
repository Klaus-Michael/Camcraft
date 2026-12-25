//! Rotary Parallel's radial stepdown (#7472): the laid raster planned
//! once at the stock to leave (#7409's grown ball), then cut once per
//! level of the shared ladder (`rotary_ladder`, #7470), top level first.
//! Each level holds the plan's stations outside its own floor cylinder
//! ([`Air::hold`]), cuts only its spans that meet stock ([`Air::spans`])
//! and links them by the kind's own radial relink, on cylinders raised
//! clear of the stock.
//!
//! **The floor holds along a move, not only at its ends.** The hold
//! moves stations. A chord between two held stations dips under the
//! floor by its sagitta, `need * (1 - cos(turn / 2))`, `turn` the angle
//! the chord turns about the axis and `need` the floor plus the ball. A
//! raster pass lies in a plane beside the axis, not through it, so one
//! chord can turn far (up a shoulder, round a bar's end). The plan's
//! cut is therefore made dense ONE time, for every level ([`dense`]):
//! no chord turns by more than the angle whose sagitta at the stock's
//! radius plus the ball is the chord budget. Every level reads those
//! same stations, so:
//! - a held chord stays within one budget of its floor (the hold keeps
//!   each station's azimuth, and no `need` passes the stock's);
//! - a move with both ends outside the level above's floor is that
//!   level's identical move (neither end was held there), which is what
//!   the shared retrace test assumes.
//!
//! The pose is the kind's own (`rotary::posed`): with no lead and no
//! lag, the radial of the move's own end centre, as the shared air test
//! reads it; under a lean, within `lead + lag` of it, as it bounds it.
//!
//! The hold moves a centre out along its radial. That is free of the
//! part on a shape of revolution with no undercut; beside a wall that
//! faces the radial (a keyway's side) it is not. So every held move is
//! proved ([`Plan::proved`]): its ball keeps the planned radius off the
//! part, or stands no nearer the part than the plan's own move there.
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; the sagitta of a chord of a circle is
//! elementary geometry. Our own composition over the kernel's own
//! laws. No vendor material consulted.

use std::cell::Cell;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{GenError, ARC_FIT_TOL};
use crate::verify::AvoidSpec;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::rotary::{rotary_parallel_laid, Laid};
use super::rotary_flow_guard::{prove_within, seg_clearance};
use super::rotary_flow_ladder::Levels;
use super::rotary_flow_pass::{boxes_of, TOUCH};
use super::rotary_flow_unwrap::{self, Basis};
use super::rotary_ladder::{allowances, check_ladder, ladder_note, level_floors, Air, AirSpec, Ladder};
use super::rotary_leave::{check_leave, grown_finish, lay_down, leave_note, named};
use super::rotary_links;
use super::rotary_parallel_dense::{dense, near_axis};
use super::tilt::AxisControl;

const KIND: &str = "Rotary Parallel";

/// What a Rotary Parallel run reads (`rotary_parallel_leave_avoiding`'s
/// own arguments): the part, the setup's stock, the picked faces, the
/// axis, the params, the pose law, the radial heights, the stock to
/// leave and the "Do not touch" items.
#[derive(Clone, Copy)]
pub struct ParallelJob<'a> {
    pub facets: &'a [Triangle],
    pub stock: Option<&'a [Triangle]>,
    pub picked: Option<&'a [Triangle]>,
    pub ax: Axis,
    pub p: &'a Finish3DParams,
    pub c: &'a AxisControl,
    pub radial: RadialHeights,
    pub leave: f64,
    /// The op's "Do not touch" items (#7407): the one pass keeps clear
    /// of them; a stepdown refuses them by name.
    pub avoid: Option<&'a AvoidSpec>,
}

/// [`super::rotary_parallel_leave`] cut in radial levels of
/// `l.stepdown` from the setup stock's outer radius about the axis down
/// to the stock to leave (#7472), skipping the air the stock never held.
pub fn rotary_parallel_ladder(job: &ParallelJob<'_>, l: &Ladder) -> Result<Toolpath, GenError> {
    let plan = Plan::of(job, l)?;
    let (cut, notes) = plan.levels(None)?;
    let mut moves: Vec<Move> = Vec::new();
    for (_, level) in cut {
        join(&mut moves, level);
    }
    let mut path = plan.linked(moves, true)?;
    // The ladder's notes first; `path.lost` (#7207) is kept as it is.
    path.notes.splice(0..0, notes);
    // The swept-ball guard on the whole program, links and joins
    // included, against the bare part, as Rotary Flow's ladder does
    // (#7470), with the real ball. The raster holds the part only
    // within the kind's own tolerance (its finishing pass comes 0.0009
    // mm under the ball at the test bar's shoulder), so each move may
    // come that much under it. Each held move is already proved against
    // the plan's own move ([`Plan::proved`]).
    let tol = ARC_FIT_TOL.min(job.p.tolerance) * 0.25;
    prove_within(KIND, &path, job.facets, &boxes_of(job.facets), plan.r, tol, job.p.tolerance)?;
    Ok(path)
}

/// The levels of [`rotary_parallel_ladder`], each linked on its own:
/// the radius it holds the ball's lowest point outside (`None`: the
/// last level, the plan itself) and its program.
pub fn rotary_parallel_levels(job: &ParallelJob<'_>, l: &Ladder) -> Result<Levels, GenError> {
    let plan = Plan::of(job, l)?;
    let (cut, notes) = plan.levels(None)?;
    let n = cut.len();
    let mut out = Vec::with_capacity(n);
    for (k, (floor, moves)) in cut.into_iter().enumerate() {
        out.push((floor, plan.linked(moves, k + 1 == n)?));
    }
    // No pattern memo here (#7573 counts Rotary Flow band patterns): 0, as the shared ladder.
    Ok(Levels { cut: out, notes, hop: plan.hop + plan.rg, plans: 0 })
}

/// One level of [`rotary_parallel_levels`] with no air skipped: the
/// plan held outside `floor` (`None`: the plan itself), every pass
/// whole. The reference the air skip is read against: each move a
/// level drops is a move of this one.
pub fn rotary_parallel_held_level(job: &ParallelJob<'_>, l: &Ladder, floor: Option<f64>) -> Result<Toolpath, GenError> {
    let plan = Plan::of(job, l)?;
    // `levels(Some(_))` returns that one level, never none.
    let (cut, _) = plan.levels(Some(floor))?;
    plan.linked(cut.into_iter().flat_map(|(_, m)| m).collect(), true)
}

/// `level`'s moves after `moves`, a rapid marking the link between
/// them (the relink rebuilds every link).
fn join(moves: &mut Vec<Move>, level: Vec<Move>) {
    if let (Some(a), Some(b)) = (moves.last().map(|m| m.to), level.first().map(|m| m.from)) {
        moves.push(Move::new(MoveKind::Rapid, a, b, None));
    }
    moves.extend(level);
}

/// One level's cut and the count of air moves it skipped, from its floor
/// and the floor of the level above.
type CutLevel<'a> = dyn FnMut(Option<f64>, Option<f64>) -> Result<(Vec<Move>, usize), GenError> + 'a;

/// Each level that met stock: its floor and its cut.
type LevelCuts = Vec<(Option<f64>, Vec<Move>)>;

/// The ladder's levels, top first: each level `cut` from its floor and
/// the level above's, named in `notes` with its air moves skipped; a
/// level that cuts nothing is dropped, and the note says so.
fn ladder_levels(floors: &[Option<f64>], s: f64, notes: &mut Vec<String>, cut: &mut CutLevel<'_>) -> Result<LevelCuts, GenError> {
    let n = floors.len();
    let mut out = Vec::with_capacity(n);
    for (k, &floor) in floors.iter().enumerate() {
        let above = k.checked_sub(1).and_then(|j| floors[j]);
        let name = match floor {
            Some(f) => format!("level {} of {n} (outside {f:.3} mm)", k + 1),
            None => format!("level {n} of {n} (the part at {s:.3} mm)"),
        };
        let (moves, skipped) = cut(floor, above)?;
        if moves.is_empty() {
            notes.push(format!("{KIND}: {name} meets no stock - dropped"));
        } else {
            notes.push(format!("{KIND}: {name} skipped {skipped} air moves (outside the stock, or the level above's own)"));
            out.push((floor, moves));
        }
    }
    Ok(out)
}

/// The plan every level reads.
struct Plan<'a> {
    laid: Laid,
    /// The grown-ball params the plan was made with.
    q: Finish3DParams,
    c: &'a AxisControl,
    /// The laid frame's own axis line and basis (local x).
    lax: Axis,
    basis: Basis,
    boxes: Vec<[f64; 6]>,
    /// The cut runs' ball centres in the laid frame, dense.
    runs: Vec<Vec<Point3>>,
    stock_r: f64,
    /// The real ball, the planned ball (`r + s`) and the allowance.
    r: f64,
    rg: f64,
    s: f64,
    /// The link cylinders, tip radii of the planned ball.
    clear: f64,
    hop: f64,
    /// The most a held move's pose turns, radians.
    turn: f64,
    floors: Vec<Option<f64>>,
    notes: Vec<String>,
}

impl<'a> Plan<'a> {
    fn of(job: &ParallelJob<'a>, l: &Ladder) -> Result<Self, GenError> {
        let (p, c, s) = (job.p, job.c, job.leave);
        check_leave(KIND, s)?;
        check_ladder(KIND, l)?;
        if let Some(a) = job.avoid.filter(|a| !a.is_empty()) {
            return Err(GenError::Invalid(format!(
                "Rotary Parallel: a stepdown is not read against \"Do not touch\" items ({}) - clear them \
                 on this operation, or leave the stepdown empty: the one pass keeps clear of them",
                a.names_list()
            )));
        }
        let stock = job.stock.filter(|f| !f.is_empty()).ok_or_else(|| {
            GenError::Invalid(
                "Rotary Parallel: a stepdown needs the setup's stock - the ladder starts at the stock's \
                 outer radius about the axis; define the stock, or leave the stepdown empty"
                    .into(),
            )
        })?;
        if job.radial.top.is_some() || job.radial.bottom.is_some() {
            return Err(GenError::Invalid(
                "Rotary Parallel: a stepdown reads its top from the stock's radius and its bottom from \
                 the part - clear the radial Top and Bottom, or leave the stepdown empty"
                    .into(),
            ));
        }
        if p.entry_ramp {
            return Err(GenError::Invalid(
                "Rotary Parallel: a stepdown enters each span along the radius, at most one stepdown \
                 into the stock - it needs a centre-cutting ball; leave the stepdown empty for a tool \
                 that must ramp in"
                    .into(),
            ));
        }
        let q = if s == 0.0 { *p } else { grown_finish(p, s)? };
        let about = |e: GenError| if s == 0.0 { e } else { named(KIND, s, e) };
        let laid = rotary_parallel_laid(job.facets, Some(stock), job.picked, job.ax, &q, c, job.radial).map_err(about)?;
        let (r, rg) = (0.5 * p.tool_diameter, laid.r);
        let finite = stock.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite());
        let stock_r = rotary_links::local_rho_max(&laid.f.local_facets(stock));
        if !(finite && stock_r.is_finite() && stock_r > 0.0) {
            return Err(GenError::Invalid(
                "Rotary Parallel: the setup's stock has no finite radius about the axis - the stepdown \
                 cannot read the top of its ladder"
                    .into(),
            ));
        }
        // The chord budget: the band trim's own (a quarter of the
        // tolerance), never past the kernel's chord law.
        let budget = (0.25 * p.tolerance).min(ARC_FIT_TOL);
        let cap = 2.0 * (1.0 - (budget / (stock_r + r)).clamp(0.0, 1.0)).acos();
        let centre = |t: Point3| Point3::new(t.x, t.y, t.z + rg);
        let mut runs = Vec::new();
        for run in rotary_links::cut_runs(&laid.base.moves) {
            let mut pts: Vec<Point3> = run.first().map(|m| centre(m.from)).into_iter().collect();
            for m in run {
                match m.arc {
                    None => pts.push(centre(m.to)),
                    Some(_) => pts.extend(m.segments3(ARC_FIT_TOL).into_iter().map(|(_, e)| centre(e))),
                }
            }
            runs.push(dense(KIND, &pts, cap)?);
        }
        let lax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
        let basis = rotary_flow_unwrap::basis(&lax)?;
        // The links ride where the real ball clears the stock and the
        // planned ball the part, never lower than the user's own
        // cylinders. The index chords sag one budget.
        let rho_mesh = rotary_links::local_rho_max(&laid.local);
        let need = (stock_r + r).max(rho_mesh + rg) + 2.0 * ARC_FIT_TOL - rg;
        let clear = laid.clear.max(need);
        let hop = laid.hop.max(need).min(clear);
        let lean = (c.lead_deg.abs() + c.lag_deg.abs()).to_radians();
        let mut plan = Plan {
            boxes: boxes_of(&laid.local),
            laid, q, c, lax, basis, runs, stock_r, r, rg, s, clear, hop,
            turn: cap + 2.0 * lean,
            floors: Vec::new(),
            notes: Vec::new(),
        };
        // The plan itself, with no floor: where it meets the stock, and
        // the lowest part radius the ladder must reach - each chord's
        // nearest approach to the axis, not only its ends.
        let none = Cell::new(0usize);
        if plan.level(None, None, plan.stock_r, &none)?.is_empty() {
            return Err(GenError::Invalid(format!(
                "Rotary Parallel: the stock never reaches the part - every pass at the {s:.3} mm stock \
                 to leave lies outside the stock's {stock_r:.3} mm radius; there is nothing to cut"
            )));
        }
        let low = plan.runs.iter().flat_map(|r| r.windows(2)).map(|w| near_axis(w[0], w[1])).fold(f64::INFINITY, f64::min) - rg;
        let n = allowances(KIND, s, stock_r - low, l)?.len();
        plan.floors = level_floors(stock_r, l, n);
        plan.notes.push(ladder_note(KIND, l, &plan.floors, stock_r));
        if clear > plan.laid.clear || hop > plan.laid.hop {
            plan.notes.push(format!(
                "Rotary Parallel: the stepdown links ride the {:.3} mm cylinder (ball centre), clear of the stock",
                hop + rg
            ));
        }
        Ok(plan)
    }

    /// The ladder's levels in the laid frame, top first, with the
    /// ladder's notes: each level that met stock, its floor and its cut
    /// (rapids mark the links). `only` cuts one level at that floor with
    /// no air skipped.
    fn levels(&self, only: Option<Option<f64>>) -> Result<(LevelCuts, Vec<String>), GenError> {
        let skipped = Cell::new(0usize);
        if let Some(floor) = only {
            // A stock radius no chord clears: no move is air.
            return Ok((vec![(floor, self.level(floor, None, f64::INFINITY, &skipped)?)], Vec::new()));
        }
        let mut notes = self.notes.clone();
        let cut = ladder_levels(&self.floors, self.s, &mut notes, &mut |floor, above| {
            skipped.set(0);
            let moves = self.level(floor, above, self.stock_r, &skipped)?;
            Ok((moves, skipped.get()))
        })?;
        Ok((cut, notes))
    }

    /// One level's cut in the laid frame: every run held outside
    /// `floor`, proved, and kept on its spans that meet stock. Empty:
    /// no span met stock.
    fn level(&self, floor: Option<f64>, above: Option<f64>, stock_r: f64, skipped: &Cell<usize>) -> Result<Vec<Move>, GenError> {
        let spec = AirSpec::cylinder(stock_r, self.r, floor, above, skipped);
        let air = Air::new(&self.lax, &self.basis, spec, self.c);
        let tip = |c: &Point3| Point3::new(c.x, c.y, c.z - self.rg);
        let mut out: Vec<Move> = Vec::new();
        for run in &self.runs {
            let held = air.hold(run);
            if let Some(f) = floor {
                self.proved(f, run, &held)?;
            }
            for span in air.spans(&held) {
                let tips: Vec<Point3> = span.iter().map(tip).collect();
                let feeds = tips.windows(2).map(|w| Move::new(MoveKind::Feed, w[0], w[1], Some(self.q.feed))).collect();
                join(&mut out, feeds);
            }
        }
        Ok(out)
    }

    /// The proof of a held run: each move the hold changed keeps the
    /// planned ball (and its pose drift) off the part, or stands no
    /// nearer the part than the plan's own move between those stations.
    /// Refused by name otherwise - never cut.
    fn proved(&self, floor: f64, run: &[Point3], held: &[Point3]) -> Result<(), GenError> {
        let drift = self.rg * (1.0 - crate::det_trig::sin_cos(0.5 * self.turn.min(std::f64::consts::PI)).1);
        let want = self.rg + drift - TOUCH;
        let clear = |a: Point3, b: Point3| seg_clearance(a, b, &self.laid.local, &self.boxes, want + ARC_FIT_TOL);
        for (o, h) in run.windows(2).zip(held.windows(2)) {
            if o == h {
                continue;
            }
            let got = clear(h[0], h[1]);
            if got >= want || got >= clear(o[0], o[1]) - 1e-9 {
                continue;
            }
            let at = self.laid.f.to_world(h[1]);
            return Err(GenError::Invalid(format!(
                "Rotary Parallel: the level held outside {floor:.3} mm cannot back out along the radius at \
                 ({:.3}, {:.3}, {:.3}) - the ball would come {got:.3} mm off the part there, nearer than the \
                 finishing pass (a wall beside the radial, or an undercut); leave the stepdown empty for \
                 this part",
                at.x, at.y, at.z
            )));
        }
        Ok(())
    }

    /// `moves` (a cut of the laid frame) linked on the raised
    /// cylinders, posed, its tips laid down by the stock to leave.
    /// `last`: the program carries the plan's own notes.
    fn linked(&self, moves: Vec<Move>, last: bool) -> Result<Toolpath, GenError> {
        let mut base = Toolpath::new(moves);
        if last {
            self.laid.base.copy_notes_to(&mut base);
        }
        let about = |e: GenError| if self.s == 0.0 { e } else { named(KIND, self.s, e) };
        // No protected faces reach the links: `Plan::of` refuses a job
        // with "Do not touch" items before it plans.
        let mut path = self.laid.linked(&base, self.clear, self.hop, &self.q, self.c, None).map_err(about)?;
        if self.s > 0.0 {
            lay_down(KIND, &mut path, self.s)?;
            if last {
                path.notes.push(leave_note(KIND, self.s));
            }
        }
        Ok(path)
    }
}

#[cfg(test)]
#[path = "rotary_parallel_ladder_tests.rs"]
mod tests;
