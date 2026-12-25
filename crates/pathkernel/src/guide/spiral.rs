//! Implements the morphing spiral guide (#4895 step a4, design `docs/design/path-kernel-k0-rev3.md` 3.1 and 2.2): the blend r = r0 + (R(phi) - r0) t of the flat circle toward the boundary field, sampled on the rays of the field, then one closed lap on R(phi) (the polar blend of a circle toward a star-shaped boundary; an Archimedean spiral for a constant R; Held, On the Computational Geometry of Pocket Machining, 1991).
//!
//! - `N = ceil(max over the rays of (R - r0) / step)` turns; the point `j`
//!   of the spiral is on the ray `start + j` (mod n) at `t = j / (n N)`.
//!   On each ray the radial step per turn is `(R - r0) / N`, at most the
//!   step; between two rays it is at most the larger of the two
//!   (`docs/decisions/4895-a4-spiral-guide.md`).
//! - The closing loop is one full lap on R(phi) from the spiral end back to
//!   it: a constant R on a round wall, the contour on any other. A move of
//!   the lap that leaves the clearing region (a concave wall seen between
//!   two rays) takes the visible vertices of the contour in its wedge.
//! - Each move, the closing lap included, is checked against the clearing
//!   region grown by the tolerance; a move that leaves it is refused by name
//!   ([`SPIRAL_LEAVES`]) with its place. The spiral never runs clockwise:
//!   each move turns `2 pi / n` counter-clockwise about S.

use super::MAX_TURNS;
use super::cover::geo;
use crate::boundary::{BoundaryField, FIELD_JUMP};
use crate::region::KernelRegion;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2, Region, finite};
use std::f64::consts::TAU;

/// Refusal reason: a step, tolerance or start angle that is not valid.
pub const BAD_SPIRAL_INPUT: &str = "the morphing spiral needs a positive finite step and tolerance and a finite start angle of at most 1e6 radians";
/// Refusal reason: the start angle is not the angle of a ray of the field.
pub const SPIRAL_START_OFF_RAY: &str = "the start angle of the morphing spiral is not the angle of a ray of the boundary field";
/// Refusal reason: more turns or points than the planner makes.
pub const SPIRAL_TOO_LONG: &str = "the morphing spiral needs more turns or points than the planner makes (10000 turns, 4000000 points)";
/// Refusal reason: a move leaves the clearing region by more than the tolerance.
pub const SPIRAL_LEAVES: &str = "a move of the morphing spiral leaves the clearing region";
/// Refusal reason: the guide needs a planar clearing region.
pub const SPIRAL_NOT_PLANAR: &str = "the morphing spiral needs a planar clearing region";

/// The largest start angle (rad) taken before the reduction to one turn.
pub const MAX_START: f64 = 1e6;
/// The most points of one spiral with its closing lap (the work bound).
pub const MAX_SPIRAL_POINTS: usize = 4_000_000;

/// The inputs of the guide besides the region and the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpiralInput {
    step: f64,
    start: f64,
    tol: f64,
}

impl SpiralInput {
    /// `step`: the largest radial step per turn; `start`: the angle (rad,
    /// from +X, counter-clockwise) where the spiral leaves the flat circle,
    /// 0 in the formula of 3.1; `tol`: how far a move may stand off the
    /// clearing region. Refused ([`BAD_SPIRAL_INPUT`]) for a step or a
    /// tolerance that is not a positive finite number, or a start angle that
    /// is not finite or above [`MAX_START`] in size.
    pub fn new(step: f64, start: f64, tol: f64) -> Result<Self, Refusal> {
        if !finite(&[step, start, tol]) || step <= 0.0 || tol <= 0.0 || start.abs() > MAX_START {
            return Err(Refusal::new(Stage::Guide, BAD_SPIRAL_INPUT));
        }
        Ok(Self { step, start: start.rem_euclid(TAU), tol })
    }
}

/// The output of the guide: one continuous curve, the spiral and then the
/// closing lap, in the order of the cut (counter-clockwise about S).
#[derive(Clone, Debug, PartialEq)]
pub struct MorphSpiral {
    at: Point2,
    r0: f64,
    turns: u32,
    rays: usize,
    start_ray: usize,
    largest_step: f64,
    pts: Vec<Point2>,
}

impl MorphSpiral {
    /// S.
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    #[must_use]
    pub fn r0(&self) -> f64 {
        self.r0
    }
    /// N, the turns of the spiral before the closing lap.
    #[must_use]
    pub fn turns(&self) -> u32 {
        self.turns
    }
    /// The turns of the whole curve: N and the closing lap.
    #[must_use]
    pub fn total_turns(&self) -> f64 {
        f64::from(self.turns) + 1.0
    }
    /// The ray where the spiral starts and ends.
    #[must_use]
    pub fn start_ray(&self) -> usize {
        self.start_ray
    }
    /// The largest radial step per turn on a ray: max (R - r0) / N.
    #[must_use]
    pub fn largest_step(&self) -> f64 {
        self.largest_step
    }
    /// The whole curve: `n N + 1` spiral points, then the lap: the `n` ray
    /// points and the contour vertices that it takes (its last point is the
    /// spiral end: the lap is closed).
    #[must_use]
    pub fn pts(&self) -> &[Point2] {
        &self.pts
    }
    /// The spiral, from the flat circle to its end on R(phi).
    #[must_use]
    pub fn spiral(&self) -> &[Point2] {
        &self.pts[..=self.spiral_end()]
    }
    /// The closing lap, from the spiral end back to it.
    #[must_use]
    pub fn closing(&self) -> &[Point2] {
        &self.pts[self.spiral_end()..]
    }
    fn spiral_end(&self) -> usize {
        self.rays.saturating_mul(self.turns as usize).min(self.pts.len().saturating_sub(1))
    }
}

/// The morphing spiral guide (stage 2): pure in its inputs. Refused with
/// [`FIELD_JUMP`] (at the jump) when two neighbour rays differ by more than
/// the step. The verdict is incomplete, with the gaps of the field, when the
/// spiral disc set does not cover the piece (a confined opening spiral).
pub fn spiral_guide(r: &KernelRegion, field: &BoundaryField, input: &SpiralInput) -> Result<Verdict<MorphSpiral>, Refusal> {
    let p = r.planar().ok_or_else(|| Refusal::new(Stage::Guide, SPIRAL_NOT_PLANAR))?;
    let (at, r0, rays) = (field.at(), field.r0(), field.rays());
    let n = rays.len();
    let ray_pt = |k: usize, rad: f64| -> Point2 {
        let phi = rays[k].phi();
        Point2::new(at.x + rad * phi.cos(), at.y + rad * phi.sin())
    };
    let start_ray = start_ray(field, input.start)?;
    let reach = rays.iter().map(|ray| ray.r() - r0).fold(0.0_f64, f64::max);
    let turns = turns_for(reach, input.step)?;
    let spiral = n.checked_mul(turns as usize).ok_or_else(too_long)?;
    if spiral.checked_add(n + 1).is_none_or(|c| c > MAX_SPIRAL_POINTS) {
        return Err(too_long());
    }
    if let Some(k) = (0..n).find(|&k| (rays[(k + 1) % n].r() - rays[k].r()).abs() > input.step) {
        return Err(Refusal::new(Stage::Guide, FIELD_JUMP)
            .at(ray_pt(k, rays[k].r()))
            .fix("pick another entry point, or let the planner take the next strategy"));
    }
    let total = spiral as f64;
    let mut pts = Vec::with_capacity(spiral + n + 1);
    for j in 0..=spiral + n {
        let k = (start_ray + j) % n;
        let t = (j.min(spiral) as f64) / total;
        pts.push(ray_pt(k, r0 + (rays[k].r() - r0) * t));
    }
    if pts.iter().any(|q| !finite(&[q.x, q.y])) {
        return Err(Refusal::new(Stage::Guide, super::GUIDE_GEOMETRY_INVALID));
    }
    let room = geo(p.center().offset(input.tol))?;
    let lap = follow_contour(&pts[spiral..], &room, p.center(), at, input.tol)?;
    pts.truncate(spiral);
    pts.extend(lap);
    if let Some(out) = geo(room.clip_polyline(&pts, false))?.into_iter().find(|s| length(s) > KERNEL_TOL) {
        let place = out.first().copied().unwrap_or(at);
        return Err(Refusal::new(Stage::Guide, SPIRAL_LEAVES).at(place).fix("pick another entry point, or use a field with more rays"));
    }
    let largest_step = reach / f64::from(turns);
    let out = MorphSpiral { at, r0, turns, rays: n, start_ray, largest_step, pts };
    if field.gaps().is_empty() { Ok(Verdict::done(out)) } else { Verdict::incomplete(Stage::Guide, out, field.gaps().to_vec()) }
}

fn too_long() -> Refusal {
    Refusal::new(Stage::Guide, SPIRAL_TOO_LONG).fix("type a larger step")
}

/// `N = ceil(reach / step)`, at least 1, raised while the float quotient
/// leaves `reach / N` above the step; refused above [`MAX_TURNS`].
fn turns_for(reach: f64, step: f64) -> Result<u32, Refusal> {
    let n = (reach / step).ceil().max(1.0);
    if !n.is_finite() || n > MAX_TURNS {
        return Err(too_long());
    }
    let mut n = n as u32;
    while reach / f64::from(n) > step {
        n = n.saturating_add(1);
        if f64::from(n) > MAX_TURNS {
            return Err(too_long());
        }
    }
    Ok(n)
}

/// The ray at the angle `start`: refused when no ray is within the kernel
/// tolerance of it at the largest R of the field.
fn start_ray(field: &BoundaryField, start: f64) -> Result<usize, Refusal> {
    let rays = field.rays();
    let n = rays.len();
    let k = ((start / TAU * n as f64).round() as usize) % n;
    let off = (start - rays[k].phi()).rem_euclid(TAU);
    let off = off.min(TAU - off);
    let far = rays.iter().map(|ray| ray.r()).fold(0.0_f64, f64::max);
    if off * far > KERNEL_TOL {
        return Err(Refusal::new(Stage::Guide, SPIRAL_START_OFF_RAY).at(field.at()).fix("start the spiral on the angle of a ray of the field"));
    }
    Ok(k)
}

/// The lap `lap` (its ray points, from the spiral end back to it), where a
/// move leaves `room`: the vertices of `center` in the wedge of that move
/// that S sees (the first hit of their ray is the vertex), in angular order.
/// The caller checks the whole curve again.
fn follow_contour(lap: &[Point2], room: &Region, center: &Region, at: Point2, tol: f64) -> Result<Vec<Point2>, Refusal> {
    let polar = |q: Point2| (q.y - at.y).atan2(q.x - at.x);
    let moves: Vec<usize> = geo(room.clip_polyline(lap, false))?
        .iter()
        .filter(|s| length(s) > KERNEL_TOL)
        .filter_map(|s| {
            let mid = Point2::new(0.5 * (s[0].x + s[1].x), 0.5 * (s[0].y + s[1].y));
            let ang = polar(mid);
            (0..lap.len() - 1).find(|&i| in_wedge(ang, polar(lap[i]), polar(lap[i + 1])).is_some())
        })
        .collect();
    let mut out = Vec::with_capacity(lap.len() + 8 * moves.len());
    for (i, w) in lap.windows(2).enumerate() {
        out.push(w[0]);
        if moves.contains(&i) {
            let (a0, a1) = (polar(w[0]), polar(w[1]));
            let mut seen: Vec<(f64, Point2)> = center
                .loops()
                .iter()
                .flat_map(|l| l.points().iter().copied())
                .filter_map(|v| in_wedge(polar(v), a0, a1).map(|off| (off, v)))
                .filter(|&(_, v)| first_hit(center, at, v) >= (v.x - at.x).hypot(v.y - at.y) - tol)
                .collect();
            seen.sort_by(|x, y| x.0.total_cmp(&y.0));
            out.extend(seen.into_iter().map(|(_, v)| v));
        }
    }
    out.extend(lap.last().copied());
    Ok(out)
}

/// The angle of `ang` past `a0` when it lies strictly inside the
/// counter-clockwise wedge from `a0` to `a1` (narrower than a half turn).
fn in_wedge(ang: f64, a0: f64, a1: f64) -> Option<f64> {
    let (off, wide) = ((ang - a0).rem_euclid(TAU), (a1 - a0).rem_euclid(TAU));
    (off > 0.0 && off < wide && wide < std::f64::consts::PI).then_some(off)
}

/// The distance from `at` to the first hit of its ray through `v` on the
/// edges of `center` (infinite for none).
fn first_hit(center: &Region, at: Point2, v: Point2) -> f64 {
    let d = (v.x - at.x).hypot(v.y - at.y);
    if d <= KERNEL_TOL {
        return 0.0;
    }
    let (ux, uy) = ((v.x - at.x) / d, (v.y - at.y) / d);
    let mut best = f64::INFINITY;
    for l in center.loops() {
        let pts = l.points();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let den = ux * dy - uy * dx;
            if den.abs() < 1e-15 {
                continue;
            }
            let (qx, qy) = (a.x - at.x, a.y - at.y);
            let (t, w) = ((qx * dy - qy * dx) / den, (qx * uy - qy * ux) / den);
            if t > KERNEL_TOL && (0.0..=1.0).contains(&w) {
                best = best.min(t);
            }
        }
    }
    best
}

fn length(s: &[Point2]) -> f64 {
    s.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum()
}
