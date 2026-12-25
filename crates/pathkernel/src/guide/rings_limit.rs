//! Implements the offset rings guide with the load limit (#4895 step c1, design `docs/design/path-kernel-k0-rev3.md` 2.2 "Offset rings (waterline)", 2.4 and 5.2 to 5.4; `docs/decisions/4895-c1-rings-limit.md`): closed rings at `k x step` inside the tool-centre area (the level sets of the distance to its walls; Held, On the Computational Geometry of Pocket Machining, 1991), cut from the cleared opening outward, each ring within the step of what is cut before it (the construction reading of the load limit), so no cut is a full-width slot.
//!
//! - The rings are the loops of the tool-centre area eroded by `k x step`,
//!   `k = 0, 1, ...` until it is empty. They are cut from the deepest outward:
//!   each ring then takes new material on one side only.
//! - The construction reading: each point of a ring is within the step of
//!   what is cut before it: the next deeper ring, or the opening (the
//!   circle of the helix, the cleared column). A reading above
//!   `step x (1 + PLAN_TOL)` (the limit of the load stage, a5) is
//!   [`LOAD_OVER`], with its place. A ring with no point within the limit is
//!   a first ring with no cleared opening: [`RINGS_NO_OPENING`]; so is a
//!   part of the deepest ring that the opening does not reach. So the guide
//!   never opens with a full-width slot.
//! - A ring wholly inside the opening circle cuts nothing and is not made
//!   (a note says how many). The material reading is the load stage's
//!   ([`crate::load::load_limit`]) on [`LimitedRings::cuts`].
//! - What the tool discs along the rings and the opening leave uncut of the
//!   area is measured as for the other guides (0.1 mm2): the verdict is
//!   incomplete, with each gap named, above it.

mod reading;
#[cfg(test)]
mod tests;

use super::cover::{ARC_SAG, GUARD_AREA, NOISE_AREA, Raw, check_step, geo, lowest, pieces, planar, uncovered};
use super::rings::{MAX_RINGS, TOO_MANY_RINGS};
use crate::load::{LOAD_OVER, PLAN_TOL};
use crate::region::KernelRegion;
use crate::verdict::{Gap, Note, Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2, Region, finite, in_area};
use reading::{Grid, read, sample_count};

/// Refusal reason: a step or tolerance that is not valid.
pub const BAD_RINGS_INPUT: &str =
    "the offset rings need a finite step above 0, a finite tolerance above 0 and at most the plan tolerance (0.05 mm), and an opening with a finite centre and a finite radius of 0 or more";
/// Refusal reason: the first ring has no legal opening.
pub const RINGS_NO_OPENING: &str =
    "the first ring has no cleared opening within the step: no helix opening or cleared column reaches it, and a full-width slot is not an opening";
/// Refusal reason: the opening is not inside the tool-centre area.
pub const OPENING_OUTSIDE: &str = "the opening (the circle of the helix) is not inside the area that the tool centre can reach";
/// Refusal reason: more points or cells than the planner makes.
pub const RINGS_TOO_LONG: &str = "the offset rings need more points than the planner makes (4000000)";

/// The most points and grid cells of one plan (the work bound of the load stage reads).
pub const MAX_RING_WORK: usize = 4_000_000;
/// The points on the opening circle for its containment check and its sweep.
const OPENING_POINTS: usize = 256;

/// The inputs of the guide besides the region and the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingsInput {
    step: f64,
    tol: f64,
}

impl RingsInput {
    /// `step`: the distance between two neighbour rings, and the load limit;
    /// `tol`: how far the opening circle may stand off the tool-centre area.
    /// Refused ([`BAD_RINGS_INPUT`]) for a value that is not a positive
    /// finite number, and for a tolerance above [`PLAN_TOL`]: the coverage
    /// guard forgives the tolerance, so a larger one would read uncut stock
    /// as cleared (#7689 review).
    pub fn new(step: f64, tol: f64) -> Result<Self, Refusal> {
        if !(finite(&[step, tol]) && step > 0.0 && tol > 0.0 && tol <= PLAN_TOL) {
            return Err(Refusal::new(Stage::Guide, BAD_RINGS_INPUT));
        }
        Ok(Self { step, tol })
    }
}

/// The cleared opening: the tool-centre circle of the helix about S. The
/// helix and the flat circle clear the stock within `radius` plus the tool
/// radius of S (the entry stage; the guide reads the circle only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub(super) at: Point2,
    pub(super) radius: f64,
}

impl Opening {
    /// S and the radius (mm) of the tool-centre circle of the helix.
    /// Refused ([`BAD_RINGS_INPUT`]) for a centre or a radius that is not
    /// finite, or a radius below 0.
    pub fn new(at: Point2, radius: f64) -> Result<Self, Refusal> {
        if !(finite(&[at.x, at.y, radius]) && radius >= 0.0) {
            return Err(Refusal::new(Stage::Guide, BAD_RINGS_INPUT));
        }
        Ok(Self { at, radius })
    }
}

/// One ring: its level `k` (the distance from the walls is `k x step`) and
/// its vertices, counter-clockwise for an outer ring, not repeating the first.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    level: u32,
    pts: Vec<Point2>,
}

impl Ring {
    #[must_use]
    pub fn level(&self) -> u32 {
        self.level
    }
    #[must_use]
    pub fn pts(&self) -> &[Point2] {
        &self.pts
    }
}

/// The output: the rings in the order of the cut (deepest first), the
/// opening, the largest reading of the construction reading and its
/// resolution.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitedRings {
    opening: Opening,
    rings: Vec<Ring>,
    worst: f64,
    resolution: f64,
}

impl LimitedRings {
    #[must_use]
    pub fn opening(&self) -> Opening {
        self.opening
    }
    /// The rings, in the order of the cut.
    #[must_use]
    pub fn rings(&self) -> &[Ring] {
        &self.rings
    }
    /// The largest distance of a point of a ring to what is cut before it.
    #[must_use]
    pub fn worst(&self) -> f64 {
        self.worst
    }
    /// The most that a sampled reading stands below the exact one (mm).
    #[must_use]
    pub fn resolution(&self) -> f64 {
        self.resolution
    }
    /// The rings as closed tool-centre polylines (the first point repeated
    /// at the end), in the order of the cut: the cuts of the load stage.
    #[must_use]
    pub fn cuts(&self) -> Vec<Vec<Point2>> {
        self.rings.iter().map(|r| r.pts.iter().chain(r.pts.first()).copied().collect()).collect()
    }
}

/// The offset rings guide (stage 2): pure in its inputs. Refused by name:
/// [`RINGS_NO_OPENING`] (a first ring without a cleared opening within the
/// step), [`LOAD_OVER`] (a ring with a part farther than the limit from what
/// is cut before it), [`OPENING_OUTSIDE`], and the input and work bounds.
pub fn rings_limit(r: &KernelRegion, opening: &Opening, input: &RingsInput) -> Result<Verdict<LimitedRings>, Refusal> {
    let p = planar(r)?;
    let (rad, step) = (p.tool().radius(), input.step);
    check_step(step, rad)?;
    let center = p.center();
    opening_fits(center, opening, input.tol)?;
    let reach = center.bounds().map_or(0.0, |(lo, hi)| (hi.x - lo.x).hypot(hi.y - lo.y));
    if (reach / step) > f64::from(MAX_RINGS) {
        return Err(Refusal::new(Stage::Guide, TOO_MANY_RINGS).fix("use a larger step"));
    }
    let levels = levels(center, step)?;
    let (cap, h) = (step * (1.0 + PLAN_TOL), step * PLAN_TOL / 2.0);
    let total = levels.iter().flatten().map(|l| sample_count(l, h)).fold(0usize, usize::saturating_add);
    if total > MAX_RING_WORK {
        return Err(Refusal::new(Stage::Guide, RINGS_TOO_LONG).fix("use a larger step"));
    }
    let mut kept = Vec::new();
    let (mut worst, mut inside) = (0.0_f64, 0usize);
    for (k, level) in levels.iter().enumerate().rev() {
        let grid = match levels.get(k + 1) {
            Some(deeper) => Some(Grid::new(&deeper.iter().map(Vec::as_slice).collect::<Vec<_>>(), cap, MAX_RING_WORK).ok_or_else(too_long)?),
            None => None,
        };
        for ring in level {
            let rd = read(ring, h, grid.as_ref(), (opening.at, opening.radius));
            if let Some(why) = judge_ring(&rd, grid.is_none(), cap, h) {
                let (at, fix) = match why {
                    RINGS_NO_OPENING => (
                        ring.first().copied().unwrap_or(opening.at),
                        "open the pocket with a helix within one step of the first ring, or let the planner take the next strategy (zigzag rows)",
                    ),
                    _ => (rd.max_at, "use a smaller step, or let the planner take the next strategy"),
                };
                return Err(Refusal::new(Stage::Guide, why).at(at).fix(fix));
            }
            worst = worst.max(rd.max);
            // Only the opening clears a ring that is not cut: never the tolerance.
            if ring.iter().all(|q| (q.x - opening.at.x).hypot(q.y - opening.at.y) <= opening.radius + KERNEL_TOL) {
                inside += 1;
            } else {
                kept.push(Ring { level: u32::try_from(k).unwrap_or(u32::MAX), pts: ring.clone() });
            }
        }
    }
    let out = LimitedRings { opening: *opening, rings: kept, worst, resolution: h / 2.0 };
    let mut notes = Vec::new();
    if inside > 0 {
        notes.push(Note::new(
            Stage::Guide,
            format!("{inside} ring(s) lie inside the opening: the helix and the flat circle cleared them, so they are not cut"),
        )?);
    }
    guard(p.center(), out, notes, rad, input.tol + ARC_SAG)
}

/// The refusal of a ring by its reading, if any. A ring with no point
/// within the limit of what is cut before it is a first ring with no
/// opening ([`RINGS_NO_OPENING`]). So is a part of the deepest ring (it has
/// only the opening to lean on) that is farther than the limit. Any other
/// part above the limit, `h / 2` added for the sampling, is [`LOAD_OVER`].
fn judge_ring(rd: &reading::Reading, deepest: bool, cap: f64, h: f64) -> Option<&'static str> {
    let over = rd.max + h / 2.0 > cap;
    if rd.min > cap || (deepest && over) {
        Some(RINGS_NO_OPENING)
    } else if over {
        Some(LOAD_OVER)
    } else {
        None
    }
}

fn too_long() -> Refusal {
    Refusal::new(Stage::Guide, RINGS_TOO_LONG).fix("use a larger step")
}

/// The loops of the tool-centre area eroded by `k x step`, level by level
/// from the walls, until it is empty.
fn levels(center: &Region, step: f64) -> Result<Vec<Vec<Vec<Point2>>>, Refusal> {
    let mut out = Vec::new();
    for k in 0..=MAX_RINGS {
        let area = if k == 0 { center.clone() } else { geo(center.offset(-f64::from(k) * step))? };
        let loops: Vec<Vec<Point2>> = area.loops().iter().map(|l| l.points().to_vec()).filter(|pts| pts.len() >= 3).collect();
        if loops.is_empty() {
            return Ok(out);
        }
        out.push(loops);
    }
    Err(Refusal::new(Stage::Guide, TOO_MANY_RINGS).fix("use a larger step"))
}

/// The circle of the opening on the grown tool-centre area, or [`OPENING_OUTSIDE`].
pub(super) fn opening_fits(center: &Region, o: &Opening, tol: f64) -> Result<(), Refusal> {
    let room = geo(center.offset(tol))?;
    let bad = |q: Point2| Refusal::new(Stage::Guide, OPENING_OUTSIDE).at(q).fix("pick S inside the area, with a helix that fits");
    if !in_area(&room, o.at) {
        return Err(bad(o.at));
    }
    match circle(o).into_iter().find(|q| !in_area(&room, *q)) {
        Some(q) => Err(bad(q)),
        None => Ok(()),
    }
}

/// The points of the opening circle (none for a radius at the kernel tolerance or less).
fn circle(o: &Opening) -> Vec<Point2> {
    if o.radius <= KERNEL_TOL {
        return Vec::new();
    }
    (0..OPENING_POINTS)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / OPENING_POINTS as f64;
            Point2::new(o.at.x + o.radius * a.cos(), o.at.y + o.radius * a.sin())
        })
        .collect()
}

/// What the opening cleared, as paths for the sweep: concentric circles a
/// tool radius apart inside the circle of the helix, and a point at S (the
/// stock within the tool radius of the circle, and the flat circle inside).
pub(super) fn opening_cuts(o: &Opening, rad: f64) -> Vec<Raw> {
    let mut out = vec![Raw { pts: vec![o.at, Point2::new(o.at.x + 2.0 * KERNEL_TOL, o.at.y)], closed: false, k: 0 }];
    let mut r = o.radius;
    while r > KERNEL_TOL && out.len() < 1000 {
        let pts = (0..OPENING_POINTS).map(|i| {
            let a = std::f64::consts::TAU * i as f64 / OPENING_POINTS as f64;
            Point2::new(o.at.x + r * a.cos(), o.at.y + r * a.sin())
        });
        out.push(Raw { pts: pts.collect(), closed: true, k: 0 });
        r -= rad;
    }
    out
}

/// The verdict by the completeness guard of the other guides: what the tool
/// discs along the rings and the opening circle leave uncut of the area.
fn guard(center: &Region, out: LimitedRings, mut notes: Vec<Note>, rad: f64, margin: f64) -> Result<Verdict<LimitedRings>, Refusal> {
    let mut cut: Vec<Raw> = out.rings.iter().map(|r| Raw { pts: r.pts.clone(), closed: true, k: r.level }).collect();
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
