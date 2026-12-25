//! The ramp along a ring onto a vertical or near-vertical wall (#8417), and
//! its two economies (#8583).
//!
//! - It starts at the level that this path already cut above the ring, not
//!   at the approach plane: the tool goes down at the plunge feed to a point
//!   ON that cut ([`cut_above`]), where its own column is open, and ramps
//!   from there. Without such a cut near the ramp start, it starts at the
//!   approach plane.
//! - Its points are fitted to helical arcs. The moves that post are the ones
//!   that are certified ([`certify`]): exact swept-ball distance to each
//!   model facet, and no move steeper than the ramp angle.
//!
//! An economy without its proof gives the plain ramp, and that one refuses by name.
//!
//! Provenance: standard helical/zig-zag contour ramp entry of published CAM
//! practice, exact segment-triangle swept-sphere clearance and the sagitta of
//! a chord; no vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{fit_arcs, Seg};

use super::super::super::params::{chord_budget, Finish3DParams};
use super::seg_clears_exact;

/// Maximum helical laps or zig-zag legs permitted for a ring ramp entry.
const MAX_RAMP_LAPS: f64 = 64.0;

/// How far the ramp start may stand from the cut above it, as a share of the
/// ball radius.
const CUT_REACH: f64 = 0.5;

/// Tries to reach the ramp length when the fit makes the walk shorter.
const LENGTH_TRIES: usize = 4;

/// Height noise that the slope check of a fitted move forgives, mm.
const SLOPE_EPS: f64 = 1e-5;

/// One move of the ramp: a straight, or a helix as an XY arc with a Z change.
#[derive(Clone, Copy)]
struct Leg {
    to: Point3,
    arc: Option<(Point2, bool)>,
}

/// A certified ramp: down to `start` from `approach_z`, then the legs.
pub(in super::super) struct RingRamp {
    pub(super) approach_z: f64,
    pub(super) start: Point3,
    legs: Vec<Leg>,
}

impl RingRamp {
    /// Lay the ramp down from the approach plane over its start.
    pub(super) fn emit(&self, b: &mut PathBuilder, feed: f64) {
        if self.start.z < self.approach_z {
            b.push(MoveKind::Plunge, self.start, Some(feed));
        }
        push_legs(b, &self.legs, feed);
    }
}

fn push_legs(b: &mut PathBuilder, legs: &[Leg], feed: f64) {
    for leg in legs {
        match leg.arc {
            Some((center, ccw)) => b.push_arc(MoveKind::Feed, leg.to, Some(feed), center, ccw),
            None => b.push(MoveKind::Feed, leg.to, Some(feed)),
        }
    }
}

fn dist(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// XY length of the arc `from -> to` about `center`.
fn arc_len(from: Point2, to: Point2, center: Point2, ccw: bool) -> f64 {
    let a0 = (from.y - center.y).atan2(from.x - center.x);
    let a1 = (to.y - center.y).atan2(to.x - center.x);
    let sweep = if ccw { a1 - a0 } else { a0 - a1 };
    dist(from, center) * sweep.rem_euclid(std::f64::consts::TAU)
}

/// Build the XY polyline of length `need` ending at `poly[0]`.
/// Closed rings wrap backwards around `poly[0..n]` (then reverse for forward
/// helical descent); open runs zig-zag along `poly` and end at `poly[0]`.
fn ring_ramp_xy(poly: &[Point2], closed: bool, need: f64) -> Result<Vec<Point2>, String> {
    let seg_count = poly.len().saturating_sub(1);
    if seg_count == 0 {
        return Err("the ring is too short for a ramp entry".into());
    }
    let mut lengths = Vec::with_capacity(seg_count);
    let mut total = 0.0;
    for i in 0..seg_count {
        let d = dist(poly[i], poly[i + 1]);
        lengths.push(d);
        total += d;
    }
    if !(total.is_finite() && total > 1e-6) {
        return Err("the ring is too short for a ramp entry".into());
    }
    if need / total > MAX_RAMP_LAPS {
        return Err("the ring ramp exceeds the lap cap".into());
    }
    let mut rev = vec![poly[0]];
    let mut rem = need;
    if closed {
        // Walk backwards around the closed cycle from `poly[seg_count] == poly[0]`.
        let mut idx = seg_count;
        while rem > 1e-9 {
            let prev = if idx == 0 { seg_count - 1 } else { idx - 1 };
            let seg_len = lengths[prev];
            if seg_len <= 1e-12 {
                idx = prev;
                continue;
            }
            if seg_len <= rem + 1e-9 {
                rev.push(poly[prev]);
                rem = (rem - seg_len).max(0.0);
                idx = prev;
            } else {
                let t = (rem / seg_len).clamp(0.0, 1.0);
                let a = poly[prev + 1];
                let b = poly[prev];
                rev.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                rem = 0.0;
            }
        }
    } else {
        // Zig-zag backwards from `poly[0]`, starting forward along `0 -> seg_count`.
        let mut idx = 0usize;
        let mut forward = true;
        while rem > 1e-9 {
            let (seg_idx, next_idx) = if forward { (idx, idx + 1) } else { (idx - 1, idx - 1) };
            let seg_len = lengths[seg_idx];
            if seg_len > 1e-12 {
                if seg_len <= rem + 1e-9 {
                    rev.push(poly[next_idx]);
                    rem = (rem - seg_len).max(0.0);
                } else {
                    let t = (rem / seg_len).clamp(0.0, 1.0);
                    let a = poly[idx];
                    let b = poly[next_idx];
                    rev.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                    break;
                }
            }
            idx = next_idx;
            if idx == seg_count {
                forward = false;
            } else if idx == 0 {
                forward = true;
            }
        }
    }
    rev.reverse();
    Ok(rev)
}

/// The walk `xy` as pieces `(to, arc, XY length)`: point for point, or with
/// arcs fitted within `fit`. The fit starts again at each pass over an end
/// of `poly`, so a lap or a zig-zag leg is fitted on its own.
#[allow(clippy::type_complexity)] // one private tuple list, read once below
fn pieces(xy: &[Point2], poly: &[Point2], fit: Option<f64>) -> Vec<(Point2, Option<(Point2, bool)>, f64)> {
    let mut out = Vec::new();
    let mut at = xy[0];
    let Some(tol) = fit else {
        for &q in &xy[1..] {
            out.push((q, None, dist(at, q)));
            at = q;
        }
        return out;
    };
    let is_end = |q: Point2| q == poly[0] || q == poly[poly.len() - 1];
    let mut from = 0;
    for i in 1..xy.len() {
        if i + 1 < xy.len() && !is_end(xy[i]) {
            continue;
        }
        for seg in fit_arcs(&xy[from..=i], tol) {
            match seg {
                Seg::Line(qs) => {
                    for q in qs {
                        out.push((q, None, dist(at, q)));
                        at = q;
                    }
                }
                Seg::Arc { center, ccw, to } => {
                    out.push((to, Some((center, ccw)), arc_len(at, to, center, ccw)));
                    at = to;
                }
            }
        }
        from = i;
    }
    out
}

/// Prove the moves that post for `legs`: each keeps the ball clear of each
/// facet to within the tolerance, and with `slope` (the tangent of the ramp
/// angle) none is steeper. An arc is read as chords, and the sagitta of a
/// chord comes off the allowance.
fn certify(facets: &[Triangle], start: Point3, legs: &[Leg], r: f64, p: &Finish3DParams, slope: Option<f64>) -> Result<(), String> {
    let mut scratch = PathBuilder::new(start);
    push_legs(&mut scratch, legs, p.plunge_feed);
    for m in scratch.moves() {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let len = m.arc.map_or_else(|| dist(a, b), |arc| arc_len(a, b, arc.center, arc.ccw));
        if slope.is_some_and(|s| (m.from.z - m.to.z).abs() > s * len + SLOPE_EPS) {
            return Err("a fitted ring ramp move is steeper than the ramp angle".into());
        }
        let chords = m.segments3(p.tolerance / 8.0);
        let sag = m.arc.map_or(0.0, |arc| {
            let radius = dist(a, arc.center).max(dist(b, arc.center));
            let half = 0.5 * len / (radius.max(1e-12) * chords.len().max(1) as f64);
            radius * (1.0 - half.min(std::f64::consts::PI).cos()) + (dist(a, arc.center) - dist(b, arc.center)).abs()
        });
        let allow = p.tolerance - sag;
        let up = |q: Point3| Point3::new(q.x, q.y, q.z + r);
        if allow < 0.0 || !chords.iter().all(|(u, v)| seg_clears_exact(facets, up(*u), up(*v), r, allow)) {
            return Err("the ring ramp bites the wall".into());
        }
    }
    Ok(())
}

/// Build and certify a ramp along `poly` from `from_z` to `z_tip`. `seat`
/// moves its first point onto the cut above, or refuses it.
#[allow(clippy::too_many_arguments)] // the ramp's flat inputs
fn lay(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    from_z: f64,
    z_tip: f64,
    r: f64,
    p: &Finish3DParams,
    fit: bool,
    seat: &impl Fn(Point2) -> Option<Point2>,
) -> Result<(Point3, Vec<Leg>), String> {
    let dz = from_z - z_tip;
    if dz <= 1e-9 {
        return Ok((Point3::new(poly[0].x, poly[0].y, from_z), Vec::new()));
    }
    if !(p.ramp_angle.is_finite() && p.ramp_angle > 0.0) {
        return Err("ramp angle must be positive for a ring ramp entry".into());
    }
    // Cap at 45° so every ramp move stays well outside `plunge_law`'s 30° axial cone.
    let slope = p.ramp_angle.min(45.0).to_radians().tan();
    let need = dz / slope;
    let mut ask = need;
    for _ in 0..LENGTH_TRIES {
        let mut xy = ring_ramp_xy(poly, closed, ask)?;
        let Some(q) = seat(xy[0]) else {
            return Err("no cut stands above the ring ramp start".into());
        };
        // Onto the cut: a separate leg, or the first point itself when the
        // two are one point to the machine.
        if dist(q, xy[0]) > 1e-3 {
            xy.insert(0, q);
        } else {
            xy[0] = q;
        }
        let walk = pieces(&xy, poly, fit.then(|| chord_budget(p)));
        let total: f64 = walk.iter().map(|w| w.2).sum();
        if !(total.is_finite() && total > 1e-9) {
            return Err("the ring is too short for a ramp entry".into());
        }
        if total < need - 1e-6 {
            ask *= need / total * 1.001;
            continue;
        }
        let start = Point3::new(xy[0].x, xy[0].y, from_z);
        let mut acc = 0.0;
        let last = walk.len() - 1;
        let legs: Vec<Leg> = walk
            .iter()
            .enumerate()
            .map(|(i, &(q, arc, len))| {
                acc += len;
                let z = if i == last { z_tip } else { from_z - dz * (acc / total).clamp(0.0, 1.0) };
                Leg { to: Point3::new(q.x, q.y, z), arc }
            })
            .collect();
        certify(facets, start, &legs, r, p, fit.then_some(slope))?;
        return Ok((start, legs));
    }
    Err("the ring ramp does not reach its length".into())
}

/// The lowest level that `moves` cut last above `z_tip`: its height and the
/// moves that hold it. Only a level XY cut of an upright tool counts.
fn cut_above(moves: &[Move], z_tip: f64) -> Option<(f64, Vec<&Move>)> {
    let level = |m: &&Move| {
        m.kind != MoveKind::Rapid
            && m.axis.is_none()
            && m.rotary.is_none()
            && m.arc.is_none_or(|a| a.plane.is_xy())
            && m.from.z == m.to.z
            && (m.from.x != m.to.x || m.from.y != m.to.y)
            && m.from.z > z_tip + 1e-9
    };
    let mut cuts = moves.iter().rev().filter(level).peekable();
    let z = cuts.peek()?.from.z;
    Some((z, cuts.take_while(|m| m.from.z == z).collect()))
}

/// The point of `cuts` nearest to `s`, within `reach`. It stands on the cut
/// itself: on an arc it is moved from the chord out to the circle.
fn on_cut(cuts: &[&Move], s: Point2, reach: f64, tol: f64) -> Option<Point2> {
    let mut best: Option<(f64, Point2)> = None;
    for m in cuts {
        for (a, b) in m.segments3(tol) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let dd = dx * dx + dy * dy;
            let t = if dd > 0.0 { (((s.x - a.x) * dx + (s.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
            let mut q = Point2::new(a.x + dx * t, a.y + dy * t);
            if let Some(arc) = m.arc {
                let (c, d) = (arc.center, dist(q, arc.center));
                if d > 1e-9 {
                    let k = dist(Point2::new(m.from.x, m.from.y), c) / d;
                    q = Point2::new(c.x + (q.x - c.x) * k, c.y + (q.y - c.y) * k);
                }
            }
            let d = dist(q, s);
            if d <= reach && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, q));
            }
        }
    }
    best.map(|(_, q)| q)
}

/// Plan the ramp of one ring. `cut` is the path laid down so far, or `None`
/// for a path whose tool tilts later (swarf): that one keeps the plain ramp
/// from the approach plane, because the proofs here are for an upright tool.
#[allow(clippy::too_many_arguments)] // the ramp's flat inputs
pub(super) fn plan(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    z_tip: f64,
    r: f64,
    p: &Finish3DParams,
    approach_z_at: &impl Fn(f64, f64) -> f64,
    cut: Option<&[Move]>,
) -> Result<RingRamp, String> {
    let fits: &[bool] = if cut.is_some() { &[true, false] } else { &[false] };
    if let Some((z, cuts)) = cut.and_then(|moves| cut_above(moves, z_tip)) {
        let seat = |s: Point2| on_cut(&cuts, s, r * CUT_REACH, chord_budget(p));
        for &fit in fits {
            let Ok((start, legs)) = lay(facets, poly, closed, z, z_tip, r, p, fit, &seat) else {
                continue;
            };
            let approach_z = approach_z_at(start.x, start.y);
            let over = Point3::new(start.x, start.y, approach_z + r);
            let down = Point3::new(start.x, start.y, z + r);
            if approach_z > z && seg_clears_exact(facets, over, down, r, p.tolerance) {
                return Ok(RingRamp { approach_z, start, legs });
            }
        }
    }
    let mut why = String::new();
    for &fit in fits {
        match from_approach(facets, poly, closed, z_tip, r, p, approach_z_at, fit) {
            Ok(ramp) => return Ok(ramp),
            Err(e) => why = e,
        }
    }
    Err(why)
}

/// The ramp from the approach plane, laid again when the plane over its own
/// start is higher than the one over the ring's first point.
#[allow(clippy::too_many_arguments)] // the ramp's flat inputs
fn from_approach(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    z_tip: f64,
    r: f64,
    p: &Finish3DParams,
    approach_z_at: &impl Fn(f64, f64) -> f64,
    fit: bool,
) -> Result<RingRamp, String> {
    let at = |z: f64| lay(facets, poly, closed, z, z_tip, r, p, fit, &Some);
    let mut approach_z = approach_z_at(poly[0].x, poly[0].y);
    let (mut start, mut legs) = at(approach_z)?;
    let lifted = approach_z_at(start.x, start.y);
    if lifted > approach_z + 1e-9 {
        approach_z = lifted;
        (start, legs) = at(approach_z)?;
    }
    Ok(RingRamp { approach_z, start, legs })
}

#[cfg(test)]
#[path = "rings_ramp_along_tests.rs"]
mod tests;
