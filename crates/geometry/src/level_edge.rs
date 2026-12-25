//! A level B-rep edge in plan view, and proved bounds of how far a tool
//! move stands from it (#6594 S3a part 2). A line or circle edge of the
//! face table is moved into the setup frame and must be level there: a line
//! within [`LEVEL_MM`], a circle with its axis within [`AXIS_DEG`] of Z.
//! [`prove`] bounds the distance of EVERY point of a straight or circular
//! move to the edges, never of samples alone: the distance to a segment is
//! convex along a line, the distance to a circle has its extremes at known
//! angles, and everything else is bounded by the fact that a distance
//! changes by at most the length travelled; a piece that is not proved is
//! cut in two until it is, or it fails.
//! Provenance: our own design (#6594); plane analytic geometry and interval
//! halving from general numerical practice. No HSMWorks material consulted.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::brep_faces::{BrepEdge, EdgeCurve};
use crate::brep_faces_check::VERTEX_SLACK_MM;
use crate::geometry::{Point3, quat_rotate_point, transform_point};

/// The most a level edge may climb end to end, mm.
pub const LEVEL_MM: f64 = 0.001;
/// The most a level circle's axis may lean from Z, degrees.
pub const AXIS_DEG: f64 = 0.01;
/// A piece shorter than this that is still not proved is refused, mm.
const PIECE_MIN_MM: f64 = 2e-4;

/// The farthest a number of an edge or a centre of a move may be from zero,
/// mm (100 m). Past it the rounding of `f64` is no longer far under the
/// budget of a ride, and nothing is proved.
pub const HORIZON_MM: f64 = 100_000.0;

pub type P2 = [f64; 2];

/// The curve of a [`LevelEdge`] in plan view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlatCurve {
    Line { a: P2, b: P2 },
    /// `c + r (cos t, sin t)` for t from `lo` over `span > 0`, anticlockwise.
    Arc { c: P2, r: f64, lo: f64, span: f64 },
}

/// A level exact edge in the frame it was moved to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelEdge {
    pub curve: FlatCurve,
    pub z: f64,
    /// How far a point of the edge stands from `z` at most, mm.
    pub off_level: f64,
    /// The gap that the import measured for the edge, mm.
    pub gap: f64,
    /// Plan view of the edge's two vertices, as the table lists them.
    pub ends: [P2; 2],
}

fn d2(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl LevelEdge {
    /// `e` moved by the rigid pose (`pos`, `rot`), or why no ride may use it.
    pub fn of(e: &BrepEdge, pos: Point3, rot: [f64; 4]) -> Result<Self, &'static str> {
        if e.seam {
            return Err("the edge is a seam of one face");
        }
        let Some(gap) = e.gap_mm else {
            return Err("the gap of the edge was not measured");
        };
        if !(gap.is_finite() && gap >= 0.0) {
            return Err("the gap of the edge is not a length");
        }
        let at = |p: [f64; 3]| transform_point(Point3::new(p[0], p[1], p[2]), pos, rot);
        let dir = |p: [f64; 3]| quat_rotate_point(rot, Point3::new(p[0], p[1], p[2]));
        let (v0, v1) = (at(e.ends[0]), at(e.ends[1]));
        let ends = [[v0.x, v0.y], [v1.x, v1.y]];
        let (curve, zs) = match &e.curve {
            EdgeCurve::Line { a, b } => {
                let (a, b) = (at(*a), at(*b));
                let (p, q) = ([a.x, a.y], [b.x, b.y]);
                if d2(p, q) <= VERTEX_SLACK_MM {
                    return Err("the edge has no length in plan view");
                }
                (FlatCurve::Line { a: p, b: q }, [a.z, b.z])
            }
            EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
                let (c, n, x) = (at(*center), dir(*axis), dir(*x));
                let (nl, xl) = ((n.x * n.x + n.y * n.y + n.z * n.z).sqrt(), x.x.hypot(x.y));
                let ok = [nl, xl, *radius].iter().all(|v| v.is_finite() && *v > 1e-9) && start.is_finite() && sweep.is_finite();
                if !ok || *radius <= VERTEX_SLACK_MM || *sweep == 0.0 || sweep.abs() > TAU + 1e-9 {
                    return Err("the circle of the edge is not a circle");
                }
                if n.x.hypot(n.y) / nl > AXIS_DEG.to_radians().sin() {
                    return Err("the circle of the edge is tilted");
                }
                let up = n.z.signum();
                let (t0, dt) = (x.y.atan2(x.x) + up * start, up * sweep);
                let (lo, span) = if dt < 0.0 { (t0 + dt, -dt) } else { (t0, dt) };
                (FlatCurve::Arc { c: [c.x, c.y], r: *radius, lo, span: span.min(TAU) }, [c.z, c.z])
            }
            EdgeCurve::Other | EdgeCurve::Unread => return Err("the edge is no line or circle"),
        };
        let z = (zs[0] + zs[1]) * 0.5;
        let all = [z, zs[0], zs[1], v0.z, v1.z];
        // A circle's own lean climbs over its radius beside the centre's level.
        let lean = match (&e.curve, curve) {
            (EdgeCurve::Circle { axis, .. }, FlatCurve::Arc { r, .. }) => {
                let n = dir(*axis);
                r * n.x.hypot(n.y) / n.z.abs()
            }
            _ => 0.0,
        };
        let off_level = all.iter().map(|v| (v - z).abs()).fold(lean, f64::max);
        let out = Self { curve, z, off_level, gap, ends };
        let size = match curve {
            FlatCurve::Line { a, b } => [a[0], a[1], b[0], b[1], 0.0],
            FlatCurve::Arc { c, r, .. } => [c[0], c[1], r, 0.0, 0.0],
        };
        // Not a number fails this too.
        if !all.iter().chain(ends.iter().flatten()).chain(&size).all(|v| v.abs() <= HORIZON_MM) {
            return Err("the edge has a number that is not finite, or is too far out");
        }
        if 2.0 * off_level > LEVEL_MM {
            return Err("the edge is not level");
        }
        // The curve must run between the edge's own vertices.
        let (p, q) = out.curve_ends();
        let slack = gap + VERTEX_SLACK_MM;
        let meets = |a: P2, b: P2| d2(a, ends[0]) <= slack && d2(b, ends[1]) <= slack;
        if !(meets(p, q) || meets(q, p)) {
            return Err("the curve of the edge does not end at its vertices");
        }
        Ok(out)
    }

    fn curve_ends(&self) -> (P2, P2) {
        match self.curve {
            FlatCurve::Line { a, b } => (a, b),
            FlatCurve::Arc { c, r, lo, span } => (on(c, r, lo), on(c, r, lo + span)),
        }
    }

    /// The edge's two vertices lie on one point: a whole circle.
    #[must_use]
    pub fn is_ring(&self) -> bool {
        matches!(self.curve, FlatCurve::Arc { span, .. } if span >= TAU - 1e-6)
    }

    /// The distance of `p` to the edge in plan view.
    #[must_use]
    pub fn dist(&self, p: P2) -> f64 {
        match self.curve {
            FlatCurve::Line { a, b } => to_segment(p, a, b),
            FlatCurve::Arc { c, r, lo, span } => {
                let t = (p[1] - c[1]).atan2(p[0] - c[0]);
                if (t - lo).rem_euclid(TAU) <= span {
                    (d2(p, c) - r).abs()
                } else {
                    d2(p, on(c, r, lo)).min(d2(p, on(c, r, lo + span)))
                }
            }
        }
    }

    /// Whether the mesh segment `p` to `q` on this edge runs the way the
    /// curve does. `None` when the segment does not say.
    #[must_use]
    pub fn forward(&self, p: P2, q: P2) -> Option<bool> {
        match self.curve {
            FlatCurve::Line { a, b } => {
                let d = (q[0] - p[0]) * (b[0] - a[0]) + (q[1] - p[1]) * (b[1] - a[1]);
                (d.is_finite() && d != 0.0).then_some(d > 0.0)
            }
            FlatCurve::Arc { c, .. } => {
                let (u, v) = ([p[0] - c[0], p[1] - c[1]], [q[0] - c[0], q[1] - c[1]]);
                let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
                // Near half a turn the chord fits both ways round.
                (turn != 0.0 && turn.abs() < 3.0).then_some(turn > 0.0)
            }
        }
    }

    /// The edge's points from one vertex to the other, along the curve or
    /// against it, chords within `sag`; the first and the last point are the
    /// edge's own vertices.
    #[must_use]
    pub fn walk(&self, forward: bool, sag: f64) -> Vec<P2> {
        let mut pts = self.samples(sag);
        let (p, _) = self.curve_ends();
        let [v0, v1] = self.ends;
        let (first, last) = if d2(p, v0) <= d2(p, v1) { (v0, v1) } else { (v1, v0) };
        if let Some(f) = pts.first_mut() {
            *f = first;
        }
        if let Some(l) = pts.last_mut() {
            *l = last;
        }
        if !forward {
            pts.reverse();
        }
        pts
    }

    /// Points on the edge from its start to its end (anticlockwise on a
    /// circle), chords within `sag`. Ends are the curve's own ends.
    fn samples(&self, sag: f64) -> Vec<P2> {
        match self.curve {
            FlatCurve::Line { a, b } => vec![a, b],
            FlatCurve::Arc { c, r, lo, span } => {
                let step = 2.0 * (1.0 - (sag / r).clamp(1e-12, 1.0)).acos();
                // `as` saturates, and the count is bounded.
                let n = ((span / step).ceil().clamp(4.0, 100_000.0)) as usize;
                (0..=n).map(|i| on(c, r, lo + span * i as f64 / n as f64)).collect()
            }
        }
    }

    /// The greatest distance to this edge over `m`: a bound that holds for
    /// every point of the piece.
    fn farthest(&self, m: &Piece) -> f64 {
        let (p, q, mid) = (m.at(0.0), m.at(1.0), m.at(0.5));
        let ends = self.dist(p).max(self.dist(q));
        // No point of the piece is farther than a quarter of its length
        // (along the piece) from one of the three.
        let wide = ends.max(self.dist(mid)) + m.length() * 0.25 + m.ramp();
        let tight = match (self.curve, m) {
            (FlatCurve::Line { .. }, Piece::Line { .. }) => Some(ends),
            (FlatCurve::Arc { c, r, lo, span }, _) => {
                m.radii(c).filter(|_| within_span(c, lo, span, p, q)).map(|(near, far)| (near - r).abs().max((far - r).abs()))
            }
            _ => None,
        };
        tight.map_or(wide, |t| t.min(wide))
    }
}

fn on(c: P2, r: f64, t: f64) -> P2 {
    [c[0] + r * t.cos(), c[1] + r * t.sin()]
}

fn to_segment(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    d2(p, [a[0] + t * dx, a[1] + t * dy])
}

/// Whether the piece from `p` to `q`, which turns less than half a turn
/// about `c`, stays inside the arc's angles.
fn within_span(c: P2, lo: f64, span: f64, p: P2, q: P2) -> bool {
    if span >= TAU {
        return true;
    }
    let angle = |w: P2| (w[1] - c[1]).atan2(w[0] - c[0]);
    let t = (angle(p) - lo).rem_euclid(TAU);
    let turn = (angle(q) - angle(p) + PI).rem_euclid(TAU) - PI;
    t <= span && (0.0..=span).contains(&(t + turn))
}

/// A straight or circular stretch of a tool move in plan view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    Line { a: P2, b: P2 },
    /// About `c` from angle `t0` over `turn` (signed); the two ends of the
    /// posted arc stand `r` and up to `ramp` more or less from `c`.
    Arc { c: P2, r: f64, ramp: f64, t0: f64, turn: f64 },
}

impl Piece {
    /// The arc move from `a` to `b` about `c`. `None` when the numbers give
    /// no arc.
    #[must_use]
    pub fn arc(a: P2, b: P2, c: P2, ccw: bool) -> Option<Self> {
        let (ra, rb) = (d2(a, c), d2(b, c));
        let (t0, t1) = ((a[1] - c[1]).atan2(a[0] - c[0]), (b[1] - c[1]).atan2(b[0] - c[0]));
        let turn = if ccw { (t1 - t0).rem_euclid(TAU) } else { -(t0 - t1).rem_euclid(TAU) };
        let ok = [ra, rb, c[0].abs(), c[1].abs()].iter().all(|v| *v <= HORIZON_MM) && ra > 1e-9 && turn.is_finite() && turn != 0.0;
        ok.then_some(Self::Arc { c, r: ra, ramp: (ra - rb).abs(), t0, turn })
    }

    /// The signed turn of the piece about its own centre; a line has none.
    #[must_use]
    pub fn turn(&self) -> f64 {
        match *self {
            Self::Line { .. } => 0.0,
            Self::Arc { turn, .. } => turn,
        }
    }

    pub(crate) fn at(&self, s: f64) -> P2 {
        match *self {
            Self::Line { a, b } => [a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])],
            Self::Arc { c, r, t0, turn, .. } => on(c, r, t0 + s * turn),
        }
    }

    fn length(&self) -> f64 {
        match *self {
            Self::Line { a, b } => d2(a, b),
            Self::Arc { r, ramp, turn, .. } => (r + ramp) * turn.abs(),
        }
    }

    fn ramp(&self) -> f64 {
        match *self {
            Self::Line { .. } => 0.0,
            Self::Arc { ramp, .. } => ramp,
        }
    }

    fn halves(&self) -> [Self; 2] {
        match *self {
            Self::Line { a, b } => {
                let m = self.at(0.5);
                [Self::Line { a, b: m }, Self::Line { a: m, b }]
            }
            Self::Arc { c, r, ramp, t0, turn } => {
                let h = turn * 0.5;
                [Self::Arc { c, r, ramp, t0, turn: h }, Self::Arc { c, r, ramp, t0: t0 + h, turn: h }]
            }
        }
    }

    /// The least and the greatest distance of the piece from `o`, where the
    /// piece surely turns less than half a turn about `o`; else `None`.
    fn radii(&self, o: P2) -> Option<(f64, f64)> {
        let (p, q) = (d2(self.at(0.0), o), d2(self.at(1.0), o));
        match *self {
            Self::Line { a, b } => {
                let near = to_segment(o, a, b);
                (near > 0.5 * p.max(q)).then_some((near, p.max(q)))
            }
            Self::Arc { c, r, ramp, t0, turn } => {
                let off = d2(c, o);
                if !(off <= 0.25 * r && turn.abs() <= FRAC_PI_2 + 1e-9) {
                    return None;
                }
                let phi = (c[1] - o[1]).atan2(c[0] - o[0]);
                let from = if turn < 0.0 { t0 + turn } else { t0 };
                let passes = |t: f64| (t - from).rem_euclid(TAU) <= turn.abs();
                let far = if passes(phi) { r + off } else { p.max(q) };
                let near = if passes(phi + PI) { r - off } else { p.min(q) };
                Some((near - ramp, far + ramp))
            }
        }
    }
}

/// An edge as [`prove`] reads it: what the ride may be off by beside it.
#[derive(Debug, Clone, Copy)]
pub struct Allowed {
    pub edge: LevelEdge,
    /// The largest error of the ride at this edge, mm. Not positive: the
    /// edge can carry no ride.
    pub mm: f64,
}

/// Proves that every point of the piece `m` stands within the allowance of
/// one of `edges`, or `None`. The answer is how much of the allowance is left
/// at the worst place, mm. `work` is paid one for each edge test; when it is
/// spent nothing more is proved. `on` hears each part of the piece with the
/// number of every edge that the whole part stands on.
pub fn prove(m: &Piece, edges: &[Allowed], work: &mut usize, on: &mut dyn FnMut(usize, &Piece)) -> Option<f64> {
    *work = work.checked_sub(edges.len().max(1))?;
    let whole = match m {
        Piece::Arc { turn, .. } => turn.abs() <= FRAC_PI_2 + 1e-9,
        Piece::Line { .. } => true,
    };
    if whole {
        // An end that is off already fails the piece: no need to cut on.
        for p in [m.at(0.0), m.at(1.0)] {
            if !edges.iter().any(|e| e.mm > 0.0 && e.edge.dist(p) <= e.mm) {
                return None;
            }
        }
        let mut left = f64::NEG_INFINITY;
        for (i, e) in edges.iter().enumerate().filter(|(_, e)| e.mm > 0.0) {
            let spare = e.mm - e.edge.farthest(m);
            if spare >= 0.0 {
                on(i, m);
            }
            left = left.max(spare);
        }
        if left >= 0.0 {
            return Some(left);
        }
    }
    if m.length() <= PIECE_MIN_MM {
        return None;
    }
    let [a, b] = m.halves();
    Some(prove(&a, edges, work, on)?.min(prove(&b, edges, work, on)?))
}

#[cfg(test)]
#[path = "level_edge_tests.rs"]
mod tests;
