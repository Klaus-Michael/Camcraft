//! The contact angle of a flat V2 path, read from its geometry and not from
//! a grid (#7791; the finding is in the review of #8805). A point just
//! outside the rim of the tool stands in material when it is inside the walls
//! and no earlier cut at that height or below came nearer to it than the tool
//! radius. The contact angle is the longest arc of such points on the front
//! half of the rim.
//!
//! `crate::quality::measure` reads a straight move each 0.3 mm, and its
//! reading changes with the size of the cells: it was up to 13 degrees low.
//!
//! Provenance: our own; the area that a disc sweeps along a path is the set
//! of the points nearer to the path than its radius (plane geometry).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Point2, Region, point_segment_distance};
use crate::geometry::Point3;

/// How far (mm) outside the rim the points stand: thinner material than this
/// is rounding and no cut. A wall that the tool only rubs reads a few degrees
/// (3.3 on a straight wall for a radius of 3 mm, more in a tight inside
/// arc), so the reading errs to the high side.
const OUT: f64 = 0.01;
/// The points on the front half of the rim: half a degree each.
const RIM: usize = 360;
/// Each so many points are read first, for a bound.
const COARSE: usize = 8;
/// The distance (mm) between two readings of a move, and the places near its
/// two ends that are read too: the contact can fall there within 0.05 mm.
const STEP: f64 = 0.1;
const ENDS: [f64; 4] = [0.01, 0.03, 0.05, 0.075];
/// The most readings of one move.
const MOST: f64 = 1e5;
/// Two heights nearer than this (mm) are one.
const SAME_Z: f64 = 1e-6;
/// How near (mm) a move keeps to the circle of the helix to count as its end.
const ON_CIRCLE: f64 = 0.01;

/// The track of the tool centre in one move, or in its first part.
#[derive(Clone, Copy)]
enum Track {
    Line(Point2, Point2),
    /// Centre, radius, start angle and signed sweep.
    Arc(Point2, f64, f64, f64),
}

impl Track {
    fn of(m: &Move) -> Self {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let Some(arc) = m.arc.filter(|a| a.plane.is_xy()) else { return Self::Line(a, b) };
        let c = arc.center;
        let (from, to) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
        let mut sweep = if arc.ccw { (to - from).rem_euclid(TAU) } else { -(from - to).rem_euclid(TAU) };
        if (a.x - b.x).hypot(a.y - b.y) < 1e-9 {
            sweep = if arc.ccw { TAU } else { -TAU };
        }
        Self::Arc(c, (a.x - c.x).hypot(a.y - c.y), from, sweep)
    }

    fn len(&self) -> f64 {
        match *self {
            Self::Line(a, b) => (b.x - a.x).hypot(b.y - a.y),
            Self::Arc(_, r, _, s) => r * s.abs(),
        }
    }

    /// The point at the share `t` and the heading (rad) there.
    fn at(&self, t: f64) -> (Point2, f64) {
        match *self {
            Self::Line(a, b) => (Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)), (b.y - a.y).atan2(b.x - a.x)),
            Self::Arc(c, r, from, s) => {
                let a = from + t * s;
                (Point2::new(c.x + r * a.cos(), c.y + r * a.sin()), a + s.signum() * FRAC_PI_2)
            }
        }
    }

    /// The first part of the track, up to the share `t`.
    fn until(&self, t: f64) -> Self {
        match *self {
            Self::Line(a, _) => Self::Line(a, self.at(t).0),
            Self::Arc(c, r, from, s) => Self::Arc(c, r, from, t * s),
        }
    }

    fn distance(&self, q: Point2) -> f64 {
        match *self {
            Self::Line(a, b) => point_segment_distance(q, a, b),
            Self::Arc(c, r, from, s) => {
                let turn = (q.y - c.y).atan2(q.x - c.x) - from;
                let turn = if s >= 0.0 { turn.rem_euclid(TAU) } else { (-turn).rem_euclid(TAU) };
                if turn <= s.abs() {
                    return ((q.x - c.x).hypot(q.y - c.y) - r).abs();
                }
                let end = |t: f64| self.at(t).0;
                let far = |e: Point2| (e.x - q.x).hypot(e.y - q.y);
                far(end(0.0)).min(far(end(1.0)))
            }
        }
    }
}

/// The largest contact angle (deg) of the flat feeds of `path` in the solid
/// `walls`, for a tool of radius `r`, and its place. Each helix, and the flat
/// circle that closes it, are the entry into solid material and are not read.
/// A path that is not finite reads as a NaN angle.
pub(in crate::machining2d) fn largest(walls: &Region, path: &Toolpath, r: f64) -> (f64, Point2) {
    if !path.all_finite() || !(r.is_finite() && r > 0.0) {
        return (f64::NAN, Point2::new(0.0, 0.0));
    }
    let mut cleared: Vec<(f64, Track)> = Vec::new();
    let mut bore: Option<(Point2, f64)> = None;
    let mut worst = (0.0_f64, Point2::new(0.0, 0.0));
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let (z, track) = (m.to.z, Track::of(m));
        let planar = (m.to.z - m.from.z).abs() <= 1e-9;
        if let Some(a) = m.arc.filter(|a| a.plane.is_xy() && !planar) {
            bore = Some((a.center, (m.from.x - a.center.x).hypot(m.from.y - a.center.y)));
        } else if planar && !bore.is_some_and(|b| closes(m, b)) {
            bore = None;
            // Only a cut that comes near to some part of this move matters.
            let (mid, wide) = (track.at(0.5).0, 0.5 * track.len() + reach(r));
            let near: Vec<Track> = cleared.iter().filter(|c| c.0 <= z + SAME_Z && c.1.distance(mid) < wide).map(|c| c.1).collect();
            let (deg, at) = one(walls, &near, &track, r, worst.0);
            if deg > worst.0 {
                worst = (deg, at);
            }
        }
        // A move that goes down or up is on the floor at its lower end only.
        let low = if m.from.z < m.to.z { track.at(0.0).0 } else { track.at(1.0).0 };
        cleared.push(if planar { (z, track) } else { (z.min(m.from.z), Track::Line(low, low)) });
    }
    worst
}

/// The flat move `m` stays on the circle of the helix. The middle of each
/// chord too: a chord across the circle has its two ends on it.
fn closes(m: &Move, (c, rad): (Point2, f64)) -> bool {
    let on = |x: f64, y: f64| ((x - c.x).hypot(y - c.y) - rad).abs() <= ON_CIRCLE;
    m.segments3(0.001).iter().all(|(a, b): &(Point3, Point3)| on(a.x, a.y) && on(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)) && on(b.x, b.y))
}

/// The distance from the tool centre within which a cut can clear a point of
/// the rim.
fn reach(r: f64) -> f64 {
    2.0 * r + 2.0 * OUT
}

/// The longest run of true.
fn longest(hits: impl Iterator<Item = bool>) -> usize {
    let (mut run, mut most) = (0, 0);
    for h in hits {
        run = if h { run + 1 } else { 0 };
        most = most.max(run);
    }
    most
}

/// The largest contact angle of one move after the cuts `before`, if it is
/// over `least` (deg); else `least`.
fn one(walls: &Region, before: &[Track], track: &Track, r: f64, least: f64) -> (f64, Point2) {
    let len = track.len();
    let mut worst = (least, track.at(0.0).0);
    if len <= 1e-9 {
        return worst;
    }
    let n = (len / STEP).ceil().clamp(1.0, MOST) as usize;
    let even = (1..=n).map(|i| i as f64 / n as f64);
    let ends = ENDS.iter().filter(|e| **e < len).flat_map(|e| [e / len, 1.0 - e / len]);
    for t in even.chain(ends) {
        let (p, ahead) = track.at(t);
        // The newest cut first: it clears the most points.
        let mut near = vec![track.until(t)];
        near.extend(before.iter().rev().filter(|b| b.distance(p) < reach(r)));
        let stands = |k: usize| {
            let a = ahead - FRAC_PI_2 + PI * (k as f64 + 0.5) / RIM as f64;
            let q = Point2::new(p.x + (r + OUT) * a.cos(), p.y + (r + OUT) * a.sin());
            near.iter().all(|b| b.distance(q) > r + 0.5 * OUT) && walls.contains(q)
        };
        // An arc of n points holds at least n / COARSE - 1 of each COARSE-th
        // point: where that bound is not over the worst arc, nothing is lost.
        let bound = COARSE * (longest((0..RIM).step_by(COARSE).map(stands)) + 1);
        if 180.0 * bound as f64 / RIM as f64 <= worst.0 {
            continue;
        }
        let deg = 180.0 * longest((0..RIM).map(stands)) as f64 / RIM as f64;
        if deg > worst.0 {
            worst = (deg, p);
        }
    }
    worst
}

#[cfg(test)]
#[path = "v2_contact_tests.rs"]
mod tests;
