//! Implements the load limit refusal of the load stage (#4895 step a5, design `docs/design/path-kernel-k0-rev3.md` 5 and 8.1; `docs/decisions/4895-load-limit-check.md`, `docs/decisions/4895-a5-load-limit.md`): the material reading of each cutting move (`width.rs`) against the step, refused by name above it, with the load places of the concave wall corners (Q16) as the only exempt places (the radial depth of cut, Altintas 2000, ch. 2; our own design notes).
//!
//! - A reading above `step x (1 + PLAN_TOL)` outside a load place is
//!   [`LOAD_OVER`], with the place, the reading and the step.
//! - A read whose whole diameter is material (a 180 deg cut) is
//!   [`FULL_WIDTH_SLOT`]; milestone a has no named slot, so it has no
//!   exemption, in a load place either.
//! - A load place is the disc of one tool radius about a sharp convex vertex
//!   of the clearing region. The caller gives the corner places of the
//!   boundary field (a3, which defines the sharp vertex); each one is checked
//!   against this region, its vertex and its two walls
//!   ([`LOAD_PLACE_NOT_A_CORNER`]). The tolerance is at most the tool
//!   radius. A reading above the limit there is a note with its place.
//! - The spiral is checked here (check only): its load is never the
//!   constant engagement on the stock, so `STOCK_REACH_ELSEWHERE` does not
//!   reach it.

use super::stage::LOAD_NOT_PLANAR;
use super::width::{Cells, Width, queries, walk, width};
use super::{PLAN_TOL, StockRead, law::SAMPLES_PER_R};
use crate::boundary::CornerPlace;
use crate::region::KernelRegion;
use crate::verdict::{Note, Refusal, Stage, Verdict};
use crate::{Point2, Region, finite, to_loops};

/// Refusal reason: a cut takes more new material than the step.
pub const LOAD_OVER: &str = "a cut takes a radial width of new material above the step, outside a load place (the load limit)";
/// Refusal reason: a cut takes the full width of the tool.
pub const FULL_WIDTH_SLOT: &str = "a cut takes the full width of the tool (180 deg contact) outside a named slot";
/// Refusal reason: a step or tolerance that is not valid.
pub const BAD_LIMIT_INPUT: &str =
    "the load limit needs a finite step above 0 and at most the tool diameter, and a finite tolerance above 0 and at most the tool radius";
/// Refusal reason: a cut point that is not finite or out of range.
pub const BAD_LIMIT_CUT: &str = "the load limit reads cut points with finite coordinates of at most 1e12 in size only";
/// Refusal reason: a named load place that is not a sharp convex vertex.
pub const LOAD_PLACE_NOT_A_CORNER: &str =
    "a load place must be a corner place of the boundary field at a sharp convex vertex of this clearing region (a concave wall corner, Q16)";
/// Refusal reason: more reads than the planner makes.
pub const LIMIT_TOO_LONG: &str = "the load limit needs more reads than the planner makes (4000000)";

/// Refusal reason: more stock queries than the planner makes.
pub const LIMIT_TOO_MUCH_STOCK: &str = "the load limit needs more stock queries than the planner makes (4000000)";

/// The most reads of one check (the work bound, the bound of the spiral points).
/// The same number bounds the stock queries of the whole check.
pub const MAX_LIMIT_READS: usize = 4_000_000;
/// The largest coordinate of a cut point.
pub const MAX_LIMIT_COORD: f64 = 1e12;

/// The inputs of the check besides the region, the stock and the cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitInput {
    step: f64,
    tol: f64,
    corners: Vec<CornerPlace>,
}

impl LimitInput {
    /// `step`: the largest radial width of new material; `tol`: how far a
    /// named corner may lie from its vertex (at most the tool radius,
    /// checked by [`load_limit`]). Refused at the recipe
    /// ([`BAD_LIMIT_INPUT`]) for a value that is not a positive finite number.
    pub fn new(step: f64, tol: f64) -> Result<Self, Refusal> {
        if !(finite(&[step, tol]) && step > 0.0 && tol > 0.0) {
            return Err(Refusal::new(Stage::Recipe, BAD_LIMIT_INPUT));
        }
        Ok(Self { step, tol, corners: Vec::new() })
    }
    /// The corner places of the boundary field (a3) whose vertices give the
    /// load places.
    #[must_use]
    pub fn with_corners(mut self, places: &[CornerPlace]) -> Self {
        self.corners = places.to_vec();
        self
    }
    #[must_use]
    pub fn step(&self) -> f64 {
        self.step
    }
}

/// A reading above the limit in a load place: the vertex, the place of the
/// read and the reading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExemptRead {
    pub corner: Point2,
    pub at: Point2,
    pub reading: f64,
}

/// The result of the check: the largest reading outside the load places,
/// the reads, the worst exempt read of each load place, and the most that a
/// reading can stand above the exact width of one band (the read spacing
/// and the stock pieces).
#[derive(Clone, Debug, PartialEq)]
pub struct LimitReading {
    pub step: f64,
    pub worst: f64,
    pub worst_at: Option<Point2>,
    pub reads: usize,
    pub exempt: Vec<ExemptRead>,
    pub resolution: f64,
}

/// A refused check: the named refusal with its place, and for
/// [`LOAD_OVER`] and [`FULL_WIDTH_SLOT`] the reading and the step.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitRefusal {
    refusal: Refusal,
    numbers: Option<Numbers>,
}

/// The numbers of a refusal: a reading and its step, or a tolerance above
/// the tool radius.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Numbers {
    Reading(f64, f64),
    Tol(f64, f64),
}

impl LimitRefusal {
    fn new(refusal: Refusal) -> Self {
        Self { refusal, numbers: None }
    }
    #[must_use]
    pub fn refusal(&self) -> &Refusal {
        &self.refusal
    }
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.refusal.reason()
    }
    /// The reading (mm) at the place, for a refusal of a read.
    #[must_use]
    pub fn reading(&self) -> Option<f64> {
        match self.numbers {
            Some(Numbers::Reading(w, _)) => Some(w),
            _ => None,
        }
    }
    /// The step (mm) that the reading broke.
    #[must_use]
    pub fn step(&self) -> Option<f64> {
        match self.numbers {
            Some(Numbers::Reading(_, s)) => Some(s),
            _ => None,
        }
    }
    /// The refusal with its numbers, for the status line.
    #[must_use]
    pub fn text(&self) -> String {
        let place = self.refusal.place().map_or(String::new(), |p| format!(" at X{:.4} Y{:.4}", p.x, p.y));
        match self.numbers {
            Some(Numbers::Reading(w, s)) => format!("{}{place}: reading {w:.4} mm, step {s:.4} mm", self.reason()),
            Some(Numbers::Tol(t, r)) => format!("{}{place}: tol {t} mm, tool radius {r} mm", self.reason()),
            None => format!("{}{place}", self.reason()),
        }
    }
}

impl From<LimitRefusal> for Refusal {
    fn from(s: LimitRefusal) -> Self {
        s.refusal
    }
}

fn refused(stage: Stage, why: &'static str, at: Option<Point2>) -> LimitRefusal {
    let r = Refusal::new(stage, why);
    LimitRefusal::new(match at.filter(|p| finite(&[p.x, p.y])) {
        Some(p) => r.at(p),
        None => r,
    })
}

/// True when the corner place `place` (a3: a sharp convex vertex, by its
/// corner sliver) is a corner of `center`: its vertex is within `tol` of a
/// vertex of `center` where the region turns left (its interior on the left
/// of each loop), and the tangent points of its round, on its two walls,
/// are within `tol` of the boundary of `center`. A place of another region
/// at a vertex of `center` that is near straight fails the walls.
fn at_corner(center: &Region, place: &CornerPlace, tol: f64) -> bool {
    let c = place.vertex();
    let walls = place.tangents().iter().all(|t| finite(&[t.x, t.y]) && to_loops(*t, center.loops()) <= tol);
    walls
        && finite(&[c.x, c.y])
        && center.loops().iter().any(|l| {
            let pts = l.points();
            let n = pts.len();
            (0..n).any(|k| {
                let (a, v, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                let cross = (v.x - a.x) * (b.y - v.y) - (v.y - a.y) * (b.x - v.x);
                n >= 3 && (v.x - c.x).hypot(v.y - c.y) <= tol && cross > 0.0
            })
        })
}

/// The load limit (stage 3, check only): reads each place of `cuts` (tool
/// centre polylines at depth, in cut order) on `stock` and refuses a reading
/// above the step outside the load places. Pure in its inputs.
pub fn load_limit(r: &KernelRegion, stock: &dyn StockRead, input: &LimitInput, cuts: &[Vec<Point2>]) -> Result<Verdict<LimitReading>, LimitRefusal> {
    let p = r.planar().ok_or_else(|| refused(Stage::Load, LOAD_NOT_PLANAR, None))?;
    let (tool_r, step) = (r.tool().radius(), input.step);
    if !(tool_r > 0.0 && step <= 2.0 * tool_r) {
        return Err(refused(Stage::Recipe, BAD_LIMIT_INPUT, None));
    }
    // The tolerance grows each load place: above the tool radius it would
    // exempt cuts away from the corner (the place is one tool radius, Q16).
    if input.tol > tool_r {
        return Err(LimitRefusal { refusal: Refusal::new(Stage::Recipe, BAD_LIMIT_INPUT), numbers: Some(Numbers::Tol(input.tol, tool_r)) });
    }
    if let Some(c) = input.corners.iter().find(|c| !at_corner(p.center(), c, input.tol)) {
        return Err(refused(Stage::Load, LOAD_PLACE_NOT_A_CORNER, Some(c.vertex())));
    }
    if let Some(q) = cuts.iter().flatten().find(|q| !(finite(&[q.x, q.y]) && q.x.abs() <= MAX_LIMIT_COORD && q.y.abs() <= MAX_LIMIT_COORD)) {
        return Err(refused(Stage::Load, BAD_LIMIT_CUT, Some(*q)));
    }
    let gap = tool_r / SAMPLES_PER_R;
    let places = walk(cuts, gap, MAX_LIMIT_READS).ok_or_else(|| refused(Stage::Load, LIMIT_TOO_LONG, None))?;
    let cells = Cells::new(&places, 2.0 * tool_r);
    let delta = step * PLAN_TOL / 4.0;
    // The stock queries, counted from the discs before the first one is made
    // (a tiny step makes `delta` tiny and the pieces of one read many).
    let (mut work, bound) = (0.0, MAX_LIMIT_READS as f64);
    for i in 0..places.len() {
        work += queries(&places, &cells, i, tool_r, 2.0 * tool_r, delta);
        if !(work.is_finite() && work <= bound) {
            return Err(refused(Stage::Load, LIMIT_TOO_MUCH_STOCK, None));
        }
    }
    let cap = step * (1.0 + PLAN_TOL);
    let mut out =
        LimitReading { step, worst: 0.0, worst_at: None, reads: places.len(), exempt: Vec::new(), resolution: gap * gap / (8.0 * tool_r) + 2.0 * delta };
    for (i, pl) in places.iter().enumerate() {
        let Width { ae, full } = width(&places, &cells, i, tool_r, 2.0 * tool_r, delta, stock);
        let over = |why| LimitRefusal { refusal: Refusal::new(Stage::Load, why).at(pl.at), numbers: Some(Numbers::Reading(ae, step)) };
        if full {
            return Err(over(FULL_WIDTH_SLOT));
        }
        let corner = input.corners.iter().map(CornerPlace::vertex).find(|c| (c.x - pl.at.x).hypot(c.y - pl.at.y) <= tool_r + input.tol);
        match corner {
            Some(c) if ae > cap => match out.exempt.iter_mut().find(|e| e.corner == c) {
                Some(e) if e.reading >= ae => {}
                Some(e) => *e = ExemptRead { corner: c, at: pl.at, reading: ae },
                None => out.exempt.push(ExemptRead { corner: c, at: pl.at, reading: ae }),
            },
            Some(_) => {}
            None if ae > cap => return Err(over(LOAD_OVER)),
            None if ae > out.worst => (out.worst, out.worst_at) = (ae, Some(pl.at)),
            None => {}
        }
    }
    let notes = out
        .exempt
        .iter()
        .map(|e| {
            let text = format!(
                "load place at the corner X{:.4} Y{:.4}: the reading {:.4} mm at X{:.4} Y{:.4} is above the step {step:.4} mm; exempt (Q16)",
                e.corner.x, e.corner.y, e.reading, e.at.x, e.at.y
            );
            Note::new(Stage::Load, text).map_err(LimitRefusal::new)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Verdict::Done { out, fallbacks: Vec::new(), notes })
}
