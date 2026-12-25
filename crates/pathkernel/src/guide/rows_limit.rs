//! Implements the zigzag rows guide with the load limit (#4895 step c2, design `docs/design/path-kernel-k0-rev3.md` 2.2 "Zigzag rows", 2.4 and 5.2 to 5.4; `docs/decisions/4895-c2-rows-limit.md`): parallel rows at an angle across the tool-centre area (direction-parallel clearing; Held, On the Computational Geometry of Pocket Machining, 1991), at most the step apart, cut from the row through the cleared opening outward, each in the other direction than its neighbour, each point within the step of what is cut before it (the construction reading of the load limit), so no row is a full-width slot.
//!
//! - The rows are the lines across the area, `spacing = span / ceil (span / step)`
//!   apart (at most the step), clipped to the area. The first row is the
//!   row nearest to S; then the rows above it, then the rows below it. A
//!   row runs the other way than its neighbour.
//! - The construction reading: each point of a row is within the step of
//!   what is cut before it: the row beside it, or the opening (the circle of
//!   the helix, the cleared column). A reading above `step x (1 + PLAN_TOL)`
//!   (the limit of the load stage, a5) is [`LOAD_OVER`], with its place. A
//!   part of the first row that the opening does not reach, and a piece with
//!   no point within the limit of anything cut before it, has no legal
//!   entry: [`ROWS_NO_ENTRY`]. So the guide never cuts a full-width slot.
//! - The material reading is the load stage's ([`crate::load::load_limit`])
//!   on [`LimitedRows::cuts`]. The closing ring of the design is the finish
//!   lap of stage 7, not a clearing cut: it is not made here.
//! - What the tool discs along the rows and the opening leave uncut of the
//!   area is measured as for the other guides (0.1 mm2): the verdict is
//!   incomplete, with each gap named, above it.

mod reading;
#[cfg(test)]
mod tests;

use super::cover::{ARC_SAG, GUARD_AREA, NOISE_AREA, Raw, check_step, geo, grown_center, lowest, pieces, planar, uncovered};
use super::rings_limit::{MAX_RING_WORK, Opening, opening_cuts, opening_fits};
use super::rows::TOO_MANY_ROWS;
use crate::load::{LOAD_OVER, PLAN_TOL};
use crate::region::{EMPTY_CENTER, KernelRegion};
use crate::verdict::{Gap, Note, Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2, Region, finite};
use reading::{Frame, Layout};

/// Refusal reason: a step, tolerance or angle that is not valid.
pub const BAD_ROWS_INPUT: &str = "the zigzag rows need a finite step above 0, a finite tolerance above 0 and at most the plan tolerance (0.05), and a finite angle";
/// Refusal reason: no row has a legal entry.
pub const ROWS_NO_ENTRY: &str = "no row has a legal entry: a part of the first row, or a whole piece, is farther than the step from the cleared opening and from every row cut before it, and a full-width slot is not an entry";
/// Refusal reason: more reads than the planner makes.
pub const ROWS_TOO_LONG: &str = "the zigzag rows need more points than the planner makes (4000000)";

/// The most rows of one plan (the bound of the old row guide).
const MAX_ROWS: f64 = 100_000.0;

/// The inputs of the guide besides the region and the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowsInput {
    step: f64,
    tol: f64,
    angle: f64,
}

impl RowsInput {
    /// `step`: the most distance between two neighbour rows, and the load
    /// limit; `tol`: how far the opening circle may stand off the tool-centre
    /// area, and the shortest row; `angle_deg`: the direction of the rows
    /// from the X axis. Refused ([`BAD_ROWS_INPUT`]) for a step or a
    /// tolerance that is not a positive finite number, for a tolerance above
    /// [`PLAN_TOL`] (it is the margin of the coverage guard and the shortest
    /// row, so a larger one would read uncut stock as cleared), or an angle
    /// that is not finite.
    pub fn new(step: f64, tol: f64, angle_deg: f64) -> Result<Self, Refusal> {
        if !(finite(&[step, tol, angle_deg]) && step > 0.0 && tol > 0.0 && tol <= PLAN_TOL) {
            return Err(Refusal::new(Stage::Guide, BAD_ROWS_INPUT));
        }
        Ok(Self { step, tol, angle: angle_deg })
    }
}

/// One row piece in the order of the cut: its row index (0 is the row at the
/// least position across) and its ends in the direction of the cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    index: u32,
    from: Point2,
    to: Point2,
}

impl Row {
    #[must_use]
    pub fn index(&self) -> u32 {
        self.index
    }
    #[must_use]
    pub fn from(&self) -> Point2 {
        self.from
    }
    #[must_use]
    pub fn to(&self) -> Point2 {
        self.to
    }
}

/// The output: the rows in the order of the cut, the opening, the spacing
/// of the rows, the largest reading of the construction reading and its
/// resolution.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitedRows {
    opening: Opening,
    rows: Vec<Row>,
    spacing: f64,
    worst: f64,
    resolution: f64,
}

impl LimitedRows {
    #[must_use]
    pub fn opening(&self) -> Opening {
        self.opening
    }
    /// The row pieces, in the order of the cut.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    /// The distance between two neighbour rows (at most the step).
    #[must_use]
    pub fn spacing(&self) -> f64 {
        self.spacing
    }
    /// The largest distance of a point of a row to what is cut before it.
    #[must_use]
    pub fn worst(&self) -> f64 {
        self.worst
    }
    /// The most that a sampled reading stands below the exact one (mm).
    #[must_use]
    pub fn resolution(&self) -> f64 {
        self.resolution
    }
    /// The rows as tool-centre polylines (two points, in the direction of
    /// the cut), in the order of the cut: the cuts of the load stage.
    #[must_use]
    pub fn cuts(&self) -> Vec<Vec<Point2>> {
        self.rows.iter().map(|r| vec![r.from, r.to]).collect()
    }
}

/// The zigzag rows guide (stage 2): pure in its inputs. Refused by name:
/// [`ROWS_NO_ENTRY`] (a part of the first row that the opening does not
/// reach, a piece with nothing near it), [`LOAD_OVER`] (a row with a part
/// farther than the limit from what is cut before it),
/// [`OPENING_OUTSIDE`](super::rings_limit::OPENING_OUTSIDE), and the input
/// and work bounds.
pub fn rows_limit(r: &KernelRegion, opening: &Opening, input: &RowsInput) -> Result<Verdict<LimitedRows>, Refusal> {
    let p = planar(r)?;
    let (rad, step) = (p.tool().radius(), input.step);
    check_step(step, rad)?;
    let center = p.center();
    opening_fits(center, opening, input.tol)?;
    let (cap, h) = (step * (1.0 + PLAN_TOL), step * PLAN_TOL / 2.0);
    let (lay, crumbs) = layout(p, input, h)?;
    let Some(first) = lay.nearest(lay.frame.v(opening.at)) else {
        return Err(Refusal::new(Stage::Guide, ROWS_NO_ENTRY).at(opening.at).fix("pick S inside the area, or let the planner refuse the plan"));
    };
    let order: Vec<usize> = (first..lay.rows.len()).chain((0..first).rev()).collect();
    let mut rank = vec![0usize; lay.rows.len()];
    for (k, i) in order.iter().enumerate() {
        rank[*i] = k;
    }
    let mut kept = Vec::new();
    let mut worst = 0.0_f64;
    for i in order {
        let forward = i.abs_diff(first) % 2 == 0;
        let mut ps = lay.rows[i].clone();
        if !forward {
            ps.reverse();
        }
        for (lo, hi) in ps {
            let rd = lay.read(i, (lo, hi), h, cap, &rank, (opening.at, opening.radius));
            if let Some(why) = judge_piece(&rd, i == first, cap, h) {
                let fix = if why == ROWS_NO_ENTRY {
                    "open the pocket with a helix within one step of the whole first row, or refuse the plan (zigzag rows are the last strategy)"
                } else {
                    "use a smaller step, or an area whose rows get shorter outward from the first row"
                };
                return Err(Refusal::new(Stage::Guide, why).at(rd.max_at).fix(fix));
            }
            worst = worst.max(rd.max);
            let (a, b) = (lay.frame.at(lay.v(i), lo), lay.frame.at(lay.v(i), hi));
            let (from, to) = if forward { (a, b) } else { (b, a) };
            kept.push(Row { index: u32::try_from(i).unwrap_or(u32::MAX), from, to });
        }
    }
    let out = LimitedRows { opening: *opening, rows: kept, spacing: lay.spacing, worst, resolution: h / 2.0 };
    let mut notes = Vec::new();
    if crumbs > 0 {
        notes.push(Note::new(Stage::Guide, format!("{crumbs} row piece(s) shorter than the tolerance touch the area at one point and are not rows"))?);
    }
    guard(center, out, notes, rad, input.tol + ARC_SAG)
}

/// The rows across the tool-centre area at the angle, and the count of the
/// pieces shorter than the tolerance that were left out.
fn layout(p: &crate::region::PlanarRegion, input: &RowsInput, h: f64) -> Result<(Layout, usize), Refusal> {
    let center = p.center();
    let Some((lo, hi)) = center.bounds() else {
        return Err(Refusal::new(Stage::Region, EMPTY_CENTER).fix("use a smaller tool or a larger selection"));
    };
    let frame = Frame::new(Point2::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y)), input.angle);
    let (vmin, vmax) =
        center.loops().iter().flat_map(|l| l.points()).map(|q| frame.v(*q)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let span = vmax - vmin;
    let gaps = if span > KERNEL_TOL { (span / input.step).ceil().max(1.0) } else { 0.0 };
    if !gaps.is_finite() || gaps >= MAX_ROWS {
        return Err(Refusal::new(Stage::Guide, TOO_MANY_ROWS).fix("use a larger stepover"));
    }
    let spacing = if gaps > 0.0 { span / gaps } else { 0.0 };
    // The clip area is the centre grown by a quarter of the tolerance, so that
    // a row on the boundary is kept; the keep-out grown by the tool radius is
    // removed again (#4554).
    let clip = grown_center(p, 0.25 * input.tol)?;
    let half = 1.0 + (hi.x - lo.x).hypot(hi.y - lo.y);
    let (mut rows, mut crumbs, mut work) = (Vec::new(), 0usize, 0usize);
    for i in 0..=(gaps as usize) {
        let v = vmin + i as f64 * spacing;
        let mut ps = Vec::new();
        for piece in geo(clip.clip_polyline(&[frame.at(v, -half), frame.at(v, half)], true))? {
            let (Some(a), Some(b)) = (piece.first(), piece.last()) else { continue };
            let (ta, tb) = (frame.t(*a), frame.t(*b));
            let (lo, hi) = (ta.min(tb), ta.max(tb));
            if hi - lo < input.tol {
                crumbs += 1;
            } else {
                work = work.saturating_add(((hi - lo) / h).ceil().max(1.0) as usize + 1);
                ps.push((lo, hi));
            }
        }
        if work > MAX_RING_WORK {
            return Err(Refusal::new(Stage::Guide, ROWS_TOO_LONG).fix("use a larger step"));
        }
        ps.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.push(ps);
    }
    Ok((Layout { frame, vmin, spacing, rows }, crumbs))
}

/// The refusal of a piece by its reading, if any. A piece with no point
/// within the limit of what is cut before it has no entry
/// ([`ROWS_NO_ENTRY`]). So does a part of the first row (it has only the
/// opening to lean on) that is farther than the limit. Any other part above
/// the limit, `h / 2` added for the sampling, is [`LOAD_OVER`].
fn judge_piece(rd: &reading::Reading, first: bool, cap: f64, h: f64) -> Option<&'static str> {
    let over = rd.max + h / 2.0 > cap;
    if rd.min > cap || (first && over) {
        Some(ROWS_NO_ENTRY)
    } else if over {
        Some(LOAD_OVER)
    } else {
        None
    }
}

/// The verdict by the completeness guard of the other guides: what the tool
/// discs along the rows and the opening circle leave uncut of the area.
fn guard(center: &Region, out: LimitedRows, mut notes: Vec<Note>, rad: f64, margin: f64) -> Result<Verdict<LimitedRows>, Refusal> {
    let mut cut: Vec<Raw> = out.rows.iter().map(|r| Raw { pts: vec![r.from, r.to], closed: false, k: r.index }).collect();
    cut.extend(opening_cuts(&out.opening, rad));
    let left = uncovered(center, &cut, rad, margin)?;
    let gaps: Vec<(Region, f64)> = pieces(&left)?.into_iter().filter(|(_, a)| *a > NOISE_AREA).collect();
    let total: f64 = gaps.iter().map(|(_, a)| a).sum();
    if total > GUARD_AREA {
        let list = gaps.iter().map(|(g, a)| Gap::new(*a, lowest(g))).collect::<Result<Vec<_>, _>>()?;
        let mut v = Verdict::incomplete(Stage::Guide, out, list)?;
        if let Verdict::Incomplete { notes: n, .. } = &mut v {
            n.append(&mut notes);
        }
        return Ok(v);
    }
    if total > 0.0 {
        notes.push(Note::new(Stage::Guide, format!("{} uncovered piece(s) of {total:.4} mm2 in all stay under the 0.1 mm2 guard", gaps.len()))?);
    }
    Ok(Verdict::Done { out, fallbacks: Vec::new(), notes })
}
