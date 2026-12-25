//! The arcs of the 3D finishing clip (#8105): an arc that crosses the
//! outline of the tool-centre area is cut where it crosses, and each kept
//! piece stays an arc about the same centre. It was replaced by chords at
//! the finish tolerance, and a chord runs inside its arc: where a ring
//! rounds a convex shape the ball cut into the part by up to the tolerance.
//!
//! Provenance: our own design notes; the line-circle crossing and Newton's
//! step on it are textbook. No vendor material consulted.

use std::f64::consts::TAU;

use super::Edges;
use crate::cl::{Move, arc_under_floor};
use crate::geo2d::{ARC_TOL, Point2, Region};
use crate::geometry::Point3;

/// The most (mm) that [`slack`] gives: the pad that 'Do not touch' keeps
/// (`verify::AVOID_PAD`, 0.02) less the flattening of its outline.
const SLACK_MAX: f64 = 0.015;

/// How far (mm) an arc may stand outside the area's outline and still be
/// kept. A part's own rings ride on that outline, and stand outside it for
/// two reasons: its round corners are flattened by up to [`ARC_TOL`]
/// (`Region::offset`), and an arc leaves the ring it was fitted to by up to
/// a quarter of the finish tolerance (`finishing3d::chord_budget`). Cutting
/// there would leave a gap in the ring. Before, an arc whose chord ends
/// stood inside was kept with a bulge of up to the whole tolerance.
fn slack(tol: f64) -> f64 {
    (ARC_TOL + 0.25 * tol.max(0.0) + 1e-3).min(SLACK_MAX)
}
/// The longest step (mm) at which a piece's distance to the outline is read.
const SAMPLE_STEP: f64 = 0.1;
/// Two parameters closer than this on one arc are one crossing.
const U_EPS: f64 = 1e-9;

/// An XY arc by its parameter `u` in 0..1, read as `cl::arc_chords` reads
/// it: the radius and the height run evenly from one end to the other.
struct Turn {
    m: Move,
    o: Point2,
    r: (f64, f64),
    a0: f64,
    /// The signed sweep, positive counter-clockwise.
    d: f64,
}

impl Turn {
    /// `None` for a straight move, a vertical arc, and an arc whose centre
    /// or sweep says nothing.
    fn of(m: &Move) -> Option<Self> {
        let arc = m.arc.filter(|a| a.plane.is_xy())?;
        let o = arc.center;
        let radius = |p: Point3| (p.x - o.x).hypot(p.y - o.y);
        let angle = |p: Point3| (p.y - o.y).atan2(p.x - o.x);
        let r = (radius(m.from), radius(m.to));
        let turn = angle(m.to) - angle(m.from);
        let d = if arc.ccw { turn.rem_euclid(TAU) } else { -(-turn).rem_euclid(TAU) };
        (r.0.min(r.1) > f64::EPSILON && d.is_finite() && d != 0.0).then_some(Turn { m: *m, o, r, a0: angle(m.from), d })
    }

    /// The point at `u`; the move's own ends to the bit.
    fn at(&self, u: f64) -> Point3 {
        if u <= 0.0 {
            return self.m.from;
        }
        if u >= 1.0 {
            return self.m.to;
        }
        let (th, r) = (self.a0 + self.d * u, self.r.0 + (self.r.1 - self.r.0) * u);
        Point3::new(self.o.x + r * th.cos(), self.o.y + r * th.sin(), self.m.from.z + (self.m.to.z - self.m.from.z) * u)
    }

    /// The parameters where the arc crosses the edge `pq`, added to `out`.
    fn crossings(&self, p: Point2, q: Point2, out: &mut Vec<f64>) {
        let (ex, ey) = (q.x - p.x, q.y - p.y);
        let len = ex.hypot(ey);
        let r = 0.5 * (self.r.0 + self.r.1);
        let slip = (self.r.1 - self.r.0).abs();
        if len <= 0.0 {
            return;
        }
        // The edge's line by its unit normal: `side` is zero on it.
        let (nx, ny) = (-ey / len, ex / len);
        let side = |x: f64, y: f64| (x - p.x) * nx + (y - p.y) * ny;
        let h = side(self.o.x, self.o.y);
        if h.abs() > r + slip {
            return;
        }
        let (phi, open) = (ny.atan2(nx), (-h / r).clamp(-1.0, 1.0).acos());
        for th in [phi + open, phi - open] {
            let mut u = ((th - self.a0) * self.d.signum()).rem_euclid(TAU) / self.d.abs();
            // An end on the line can read as a whole turn further on.
            let turn = TAU / self.d.abs();
            if u > 1.0 && u - turn > -1e-6 {
                u -= turn;
            }
            // The two radii may differ by the centre's lattice step.
            for _ in 0..4 {
                let (th, r) = (self.a0 + self.d * u, self.r.0 + (self.r.1 - self.r.0) * u);
                let (g, slope) = (
                    side(self.o.x + r * th.cos(), self.o.y + r * th.sin()),
                    (self.r.1 - self.r.0) * (nx * th.cos() + ny * th.sin()) + r * self.d * (ny * th.cos() - nx * th.sin()),
                );
                let step = g / slope;
                if !step.is_finite() || step.abs() > 1e-3 {
                    break;
                }
                u -= step;
            }
            if u <= U_EPS || u >= 1.0 - U_EPS {
                continue;
            }
            let c = self.at(u);
            let along = ((c.x - p.x) * ex + (c.y - p.y) * ey) / (len * len);
            if (-1e-6..=1.0 + 1e-6).contains(&along) {
                out.push(u);
            }
        }
    }

    /// Whether the stretch from `u0` to `u1` stays within `slack` of the area.
    fn hugs(&self, edges: &Edges, allow: &Region, slack: f64, (u0, u1): (f64, f64)) -> bool {
        let long = self.r.0.max(self.r.1) * self.d.abs() * (u1 - u0);
        let n = (long / SAMPLE_STEP).ceil().clamp(8.0, 4096.0) as usize;
        (0..=n).all(|k| {
            let p = self.at(u0 + (u1 - u0) * k as f64 / n as f64);
            let p = Point2::new(p.x, p.y);
            allow.contains(p) || edges.segs.iter().any(|(a, b)| off_segment(p, *a, *b) <= slack)
        })
    }

    /// The piece from `u0` to `u1`: the move itself when whole, else an arc
    /// about the same centre, or the straight move under the arc floor.
    fn piece(&self, u0: f64, u1: f64) -> Move {
        let mut m = self.m;
        if u0 <= 0.0 && u1 >= 1.0 {
            return m;
        }
        (m.from, m.to) = (self.at(u0), self.at(u1));
        m.arc = m.arc.filter(|a| !arc_under_floor(m.from, m.to, a.center, a.ccw, a.plane));
        m
    }
}

/// The distance from `p` to the segment `ab`.
fn off_segment(p: Point2, a: Point2, b: Point2) -> f64 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let l2 = ex * ex + ey * ey;
    let t = if l2 > 0.0 { (((p.x - a.x) * ex + (p.y - a.y) * ey) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - ex * t).hypot(p.y - a.y - ey * t)
}

/// The pieces of the cut move `m` inside `allow`, in order: a straight move
/// by [`Edges::clip`], an XY arc as arcs. Any other arc (a vertical one: no
/// 3-axis finish makes it) is cut into chords at no more than [`ARC_TOL`].
pub(super) fn pieces(edges: &Edges, allow: &Region, m: &Move, tol: f64) -> Vec<Move> {
    let Some(turn) = Turn::of(m) else {
        let mut out = Vec::new();
        for (a, b) in m.segments3(tol.min(ARC_TOL)) {
            let kept = edges.clip(allow, a, b);
            out.extend(kept.into_iter().map(|(from, to)| Move { rotary: None, from, to, arc: None, ..*m }));
        }
        return out;
    };
    let mut us = vec![0.0, 1.0];
    for (p, q) in &edges.segs {
        turn.crossings(*p, *q, &mut us);
    }
    us.sort_by(f64::total_cmp);
    us.dedup_by(|x, y| (*x - *y).abs() < U_EPS);
    let mut kept: Vec<(f64, f64)> = Vec::new();
    for w in us.windows(2) {
        let mid = turn.at(0.5 * (w[0] + w[1]));
        if !allow.contains(Point2::new(mid.x, mid.y)) && !turn.hugs(edges, allow, slack(tol), (w[0], w[1])) {
            continue;
        }
        match kept.last_mut() {
            Some(last) if last.1 == w[0] => last.1 = w[1],
            _ => kept.push((w[0], w[1])),
        }
    }
    kept.into_iter().map(|(u0, u1)| turn.piece(u0, u1)).filter(|p| p.from != p.to).collect()
}

#[cfg(test)]
#[path = "finish_clip_arcs_tests.rs"]
mod tests;
