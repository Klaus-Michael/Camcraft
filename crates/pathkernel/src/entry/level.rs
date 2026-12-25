//! The exit lead-out and the descent in their level (#4629): in the plane,
//! an exit lead-out arc and each stretch of a descent at the depth of the
//! level cross no cut, no stay-down link and no lead of the level. Each move
//! of the level is a feed at one depth, so a crossing of two of them is
//! the walk crossing law: proper crossings plus passes through a vertex or
//! segment within [`KERNEL_TOL`] where the walk enters and exits on opposite
//! sides.
//! Provenance: the proper crossing of two segments as in O'Rourke,
//! "Computational Geometry in C" (2nd ed., 1998), ch. 1, through
//! `camcraft_geometry::geo2d::{point_segment_distance, segments_cross}`. No
//! vendor material consulted.

use super::exit::Exit;
use super::proof::Entry;
use super::room::path_of;
use crate::frame::PlanePoint;
use crate::link::Level;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2};
use camcraft_geometry::geo2d::{point_segment_distance, segments_cross};

/// Refusal reason: an entry feed at the depth of the level (a descent
/// stretch at depth or an entry lead) crosses a move of its level (#4629).
pub const DESCENT_CROSSES: &str = "an entry feed at the depth of its level must not cross a cut, a link or a lead of it";
/// Fallback reason: each lead-out arc that fits crosses a move of the level
/// (#4629), so the tool goes straight up.
pub const LEAD_OUT_CROSSES: &str = "each lead-out arc that fits crosses a cut, a link or a lead of its level";

/// A directed walk in the plane, open or closed, with its bounds.
#[derive(Clone, Debug)]
struct Walk {
    pts: Vec<Point2>,
    closed: bool,
    lo: Point2,
    hi: Point2,
}

impl Walk {
    fn of(raw: &[Point2]) -> Self {
        let mut pts: Vec<Point2> = Vec::with_capacity(raw.len());
        for &p in raw {
            if pts.last().is_none_or(|&q| (p.x - q.x).hypot(p.y - q.y) > 1e-9) {
                pts.push(p);
            }
        }
        let closed = pts.len() >= 4 && crate::near(pts[0], pts[pts.len() - 1]);
        if closed {
            pts.pop();
        }
        let lo = pts.iter().fold(Point2::new(f64::INFINITY, f64::INFINITY), |m, p| Point2::new(m.x.min(p.x), m.y.min(p.y)));
        let hi = pts.iter().fold(Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| Point2::new(m.x.max(p.x), m.y.max(p.y)));
        Self { pts, closed, lo, hi }
    }
    fn seg_count(&self) -> usize {
        if self.closed { self.pts.len() } else { self.pts.len().saturating_sub(1) }
    }
    fn seg(&self, i: usize) -> (Point2, Point2) {
        (self.pts[i], self.pts[(i + 1) % self.pts.len()])
    }
    fn has_neighbours(&self, i: usize) -> bool {
        self.closed || (i > 0 && i + 1 < self.pts.len())
    }
    fn prev_idx(&self, i: usize) -> Option<usize> {
        if self.closed { Some((i + self.pts.len() - 1) % self.pts.len()) } else { i.checked_sub(1) }
    }
    fn next_idx(&self, i: usize) -> Option<usize> {
        if self.closed { Some((i + 1) % self.pts.len()) } else { (i + 1 < self.pts.len()).then_some(i + 1) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

fn orient(a: Point2, b: Point2, c: Point2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn dist_to_walk(pt: Point2, q: &Walk) -> f64 {
    (0..q.seg_count()).map(|j| point_segment_distance(pt, q.seg(j).0, q.seg(j).1)).fold(f64::INFINITY, f64::min)
}

/// First neighbour from `j` along `q` (forwards or backwards) farther than
/// `2 * KERNEL_TOL` from `m`.
fn ray_far(q: &Walk, j: usize, m: Point2, back: bool) -> Option<Point2> {
    let mut cur = j;
    for _ in 0..q.pts.len() {
        cur = if back { q.prev_idx(cur)? } else { q.next_idx(cur)? };
        let pt = q.pts[cur];
        if dist(pt, m) > 2.0 * KERNEL_TOL {
            return Some(pt);
        }
    }
    None
}

/// Side of `pt` relative to a corner of `q` at `m` with incoming ray `m -> u`
/// and outgoing ray `m -> w`, or `None` when ambiguous within `KERNEL_TOL`.
fn side_at_corner(pt: Point2, m: Point2, u: Point2, w: Point2) -> Option<Side> {
    let (du, dw, dp) = ((u.x - m.x, u.y - m.y), (w.x - m.x, w.y - m.y), (pt.x - m.x, pt.y - m.y));
    let (lu, lw, lp) = (du.0.hypot(du.1), dw.0.hypot(dw.1), dp.0.hypot(dp.1));
    if !(lu > 0.0 && lw > 0.0 && lp > 0.0) {
        return None;
    }
    let near_ray = |dr: (f64, f64), lr: f64| {
        let dot = dp.0 * dr.0 + dp.1 * dr.1;
        let cross = (dp.0 * dr.1 - dp.1 * dr.0).abs();
        dot > 0.0 && cross <= KERNEL_TOL * lr
    };
    if near_ray(du, lu) || near_ray(dw, lw) {
        return None;
    }
    let ang = |d: (f64, f64)| d.1.atan2(d.0);
    let base = ang(du);
    let turn = |d: (f64, f64)| (ang(d) - base).rem_euclid(std::f64::consts::TAU);
    let span = turn(dw);
    if span <= 1e-9 || span >= std::f64::consts::TAU - 1e-9 {
        return None;
    }
    Some(if turn(dp) > span { Side::Left } else { Side::Right })
}

/// Side of `pt` relative to `q` at point `v` on `q`.
fn side_on_walk(pt: Point2, v: Point2, q: &Walk) -> Option<Side> {
    let nearest_vertex = (0..q.pts.len())
        .filter_map(|j| {
            let d = dist(v, q.pts[j]);
            (d <= KERNEL_TOL).then_some((j, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((j, _)) = nearest_vertex {
        if !q.has_neighbours(j) {
            return None;
        }
        let m = q.pts[j];
        let u = ray_far(q, j, m, true)?;
        let w = ray_far(q, j, m, false)?;
        return side_at_corner(pt, m, u, w);
    }
    let (j, _) = (0..q.seg_count())
        .map(|j| (j, point_segment_distance(v, q.seg(j).0, q.seg(j).1)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let (q0, q1) = q.seg(j);
    let len = dist(q0, q1);
    if len <= KERNEL_TOL {
        return None;
    }
    let o = orient(q0, q1, pt);
    if o > KERNEL_TOL * len {
        Some(Side::Left)
    } else if o < -KERNEL_TOL * len {
        Some(Side::Right)
    } else {
        None
    }
}

/// Split `w` along its segments at every vertex of `other` within `KERNEL_TOL`
/// so shared overlaps and edge-to-interior entries meet at explicit vertices.
fn split_walk_at(w: &Walk, other: &Walk) -> Walk {
    let mut pts = Vec::with_capacity(w.pts.len());
    for i in 0..w.seg_count() {
        let (p0, p1) = w.seg(i);
        if pts.last().is_none_or(|&prev| dist(prev, p0) > 1e-9) {
            pts.push(p0);
        }
        let (dx, dy) = (p1.x - p0.x, p1.y - p0.y);
        let len2 = dx * dx + dy * dy;
        let len = len2.sqrt();
        if len > 1e-9 {
            let mut ts = Vec::new();
            for &v in &other.pts {
                if point_segment_distance(v, p0, p1) <= KERNEL_TOL {
                    let t = ((v.x - p0.x) * dx + (v.y - p0.y) * dy) / len2;
                    if t * len > 1e-9 && (1.0 - t) * len > 1e-9 {
                        ts.push(t);
                    }
                }
            }
            ts.sort_by(f64::total_cmp);
            for t in ts {
                let q = Point2::new(p0.x + t * dx, p0.y + t * dy);
                if pts.last().is_none_or(|&prev| dist(prev, q) > 1e-9) {
                    pts.push(q);
                }
            }
        }
    }
    if !w.closed
        && let Some(&last) = w.pts.last()
        && pts.last().is_none_or(|&prev| dist(prev, last) > 1e-9)
    {
        pts.push(last);
    }
    Walk { pts, closed: w.closed, lo: w.lo, hi: w.hi }
}

/// True when the segment `u -> v` lies along one segment of `q` within `KERNEL_TOL`.
fn seg_on_walk(u: Point2, v: Point2, q: &Walk) -> bool {
    let mid = Point2::new(0.5 * (u.x + v.x), 0.5 * (u.y + v.y));
    dist_to_walk(mid, q) <= KERNEL_TOL
        && (0..q.seg_count()).any(|j| {
            let (q0, q1) = q.seg(j);
            point_segment_distance(u, q0, q1) <= KERNEL_TOL && point_segment_distance(v, q0, q1) <= KERNEL_TOL
        })
}

/// True when any shared run of `p` along `q` enters and exits on opposite
/// sides of `q`.
fn vertices_cross(p: &Walk, q: &Walk) -> bool {
    let n = p.pts.len();
    if n < 2 {
        return false;
    }
    for i in 0..n {
        if !p.has_neighbours(i) || dist_to_walk(p.pts[i], q) > KERNEL_TOL {
            continue;
        }
        let mut enter = i;
        let mut steps = 0;
        while let Some(prev) = p.prev_idx(enter) {
            if !seg_on_walk(p.pts[prev], p.pts[enter], q) {
                break;
            }
            enter = prev;
            steps += 1;
            if steps >= n {
                return false;
            }
        }
        if enter != i {
            continue;
        }
        let Some(before) = p.prev_idx(enter) else { continue };
        let mut exit = i;
        steps = 0;
        while let Some(next) = p.next_idx(exit) {
            if !seg_on_walk(p.pts[exit], p.pts[next], q) {
                break;
            }
            exit = next;
            steps += 1;
            if steps >= n {
                return false;
            }
        }
        let Some(after) = p.next_idx(exit) else { continue };
        let s_in = side_on_walk(p.pts[before], p.pts[enter], q);
        let s_out = side_on_walk(p.pts[after], p.pts[exit], q);
        if let (Some(a), Some(b)) = (s_in, s_out)
            && a != b
        {
            return true;
        }
    }
    false
}

/// True when two walks cross properly or through a vertex/end within
/// [`KERNEL_TOL`].
fn walks_cross(a: &Walk, b: &Walk) -> bool {
    let off = a.lo.x > b.hi.x + KERNEL_TOL
        || a.hi.x + KERNEL_TOL < b.lo.x
        || a.lo.y > b.hi.y + KERNEL_TOL
        || a.hi.y + KERNEL_TOL < b.lo.y;
    if off || a.seg_count() == 0 || b.seg_count() == 0 {
        return false;
    }
    for i in 0..a.seg_count() {
        let (a0, a1) = a.seg(i);
        for j in 0..b.seg_count() {
            let (b0, b1) = b.seg(j);
            if segments_cross(a0, a1, b0, b1) {
                return true;
            }
        }
    }
    let a_split = split_walk_at(a, b);
    let b_split = split_walk_at(b, a);
    vertices_cross(&a_split, &b_split) || vertices_cross(&b_split, &a_split)
}

/// A path of the level at its depth, with its bounds.
#[derive(Clone, Debug)]
pub struct Move {
    walk: Walk,
}

impl Move {
    fn of(pts: Vec<Point2>) -> Self {
        Self { walk: Walk::of(&pts) }
    }
}

/// The moves of `level` at its depth: the cuts made, the cuts planned and
/// the stay-down paths and leads of the level.
pub(super) fn moves(level: Level<'_>) -> Vec<Move> {
    let cuts = level.made().iter().chain(level.planned()).map(path_of);
    cuts.chain(level.links().iter().cloned()).filter(|p| p.len() >= 2).map(Move::of).collect()
}

/// True when `path` crosses one of `moves`.
pub(super) fn crosses(moves: &[Move], path: &[Point2]) -> bool {
    if path.len() < 2 {
        return false;
    }
    let walk = Walk::of(path);
    moves.iter().any(|m| walks_cross(&walk, &m.walk))
}

/// The stretches of the descent of `e` that feed at the depth of the level
/// (the depth where the descent ends), in the plane. The crossing law holds
/// feeds at one depth (#4629): a helix or a ramp that is above the level
/// meets no move of it there, but a stretch at its depth is a feed of the
/// level as each cut is.
#[must_use]
pub fn descent_at_depth(e: &Entry) -> Vec<Vec<Point2>> {
    let Some(d) = e.descent().last().map(|q| q.depth()) else { return Vec::new() };
    let mut out: Vec<Vec<Point2>> = Vec::new();
    let mut run: Vec<Point2> = Vec::new();
    for q in e.approach().last().into_iter().chain(e.descent()) {
        if (q.depth() - d).abs() <= KERNEL_TOL {
            run.push(q.at());
        } else if run.len() >= 2 {
            out.push(std::mem::take(&mut run));
        } else {
            run.clear();
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
    out
}

/// Every feed of `e` at the depth of the level: each stretch of its descent
/// at that depth, plus any entry lead (which runs in the cut plane at that
/// depth, including the flat circle of a helix) (#4629).
#[must_use]
pub fn feeds_at_depth(e: &Entry) -> Vec<Vec<Point2>> {
    let mut out = descent_at_depth(e);
    if let Some(lead) = e.lead() {
        let pts: Vec<Point2> = lead.pts().iter().map(PlanePoint::at).collect();
        if pts.len() >= 2 {
            out.push(pts);
        }
    }
    out
}

/// Holds each feed of `e` at the depth of the level to the crossing law
/// against `avoid`, returning [`DESCENT_CROSSES`] at the start of the first
/// crossing stretch (#4629).
pub(super) fn check_entry(e: &Entry, avoid: &[Move]) -> Result<(), Refusal> {
    for path in feeds_at_depth(e) {
        if crosses(avoid, &path) {
            let at = path.first().copied().unwrap_or(Point2::new(0.0, 0.0));
            return Err(Refusal::new(Stage::Entry, DESCENT_CROSSES)
                .at(at)
                .fix("use a smaller helix or lead radius, pre-drill a hole at the start of the cut, or cut this area first"));
        }
    }
    Ok(())
}

/// `v` when each feed of its entry at the depth of the level crosses no move
/// of `level`, else the refusal [`DESCENT_CROSSES`] at the start of the
/// crossing stretch. A planner that does not read the level is held to the
/// law this way (#4629).
pub(super) fn checked(v: Verdict<Entry>, level: Level<'_>) -> Result<Verdict<Entry>, Refusal> {
    let Some(e) = v.out() else { return Ok(v) };
    check_entry(e, &moves(level))?;
    Ok(v)
}

/// `x` when its lead-out crosses no move of `level`, else the exit with no
/// lead-out that names [`LEAD_OUT_CROSSES`]: the tool goes straight up from
/// the end of the cut. A planner that does not read the level is held to
/// the law this way (#4629).
pub(super) fn checked_exit(x: Exit, level: Level<'_>) -> Result<Exit, Refusal> {
    let out: Option<Vec<Point2>> = x.lead_out().map(|l| l.iter().map(|q| q.at()).collect());
    match out {
        Some(path) if crosses(&moves(level), &path) => x.lifted(LEAD_OUT_CROSSES),
        _ => Ok(x),
    }
}
