//! The stepdown's stock envelope lowered by what the setup's earlier
//! operations surely removed (#7511), so a level skips the air an
//! earlier rough left, not only the air outside the blank.
//!
//! The envelope holds an upper bound of the stock's radius per cell
//! ([`StockField`]). A cell may be lowered from `m` to `m'` only when
//! every point of the cell between those radii was inside a cutting
//! tool. The proof is one of convexity, on one motion at a time:
//!
//! - A milling tool's cutting part (end mill, bull nose, ball nose, tip
//!   to flute length) is convex, and a convex body moved along a
//!   straight line without turning sweeps a convex volume.
//! - The part of a cell between two radii lies inside the convex hull of
//!   eight points: the cell's four edge lines at `m'` and at
//!   `m / cos(half the cell's azimuth)`.
//! - So when all eight points are inside one such sweep, the whole part
//!   of the cell is, and no stock stands there.
//!
//! Everything else errs to stock:
//!
//! - The tool is read smaller than it is by [`SURE`] on every side: the
//!   chord of an arc, the post's arc fit and rounding, and the float
//!   noise of a cell's edge all stay inside it.
//! - A move that turns the tool, states a C angle, or does not start
//!   where the move before it ended, is not swept: what the machine's
//!   axes do in between is not known here. Only the tool standing still
//!   at its known ends counts.
//! - A rapid removes nothing. The shank and the holder remove nothing.
//!   A path that never states a pose is upright; in a path that states
//!   one, nothing counts before the first.
//! - Two motions never join to prove one cell part.
//!
//! [`StockField::carve`] also stops each cell at a floor under the stock
//! mesh, so the flutes of the operation that skips still reach the skin
//! of the uncut stock: verify's radial field reads the setup's stock
//! alone, and would call the shank a strike on material that is gone.
//!
//! Provenance: elementary convex geometry; radial rest-material reading
//! of turned work from public 4-axis CAM literature. Our own
//! composition. No vendor material consulted.

use super::{arc, hull_dist, sub, StockField, TURN_CELLS};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::machining2d::{ARC_FIT_TOL, GenError};

/// How much smaller than the real tool a cut is read, mm: the chord of
/// an arc, the arc fit of the post and its rounding, one budget each.
const SURE: f64 = 3.0 * ARC_FIT_TOL;
/// The least depth worth lowering a cell by, mm: a cell an earlier
/// motion already lowered to this one's reach fails here at once.
const STEP: f64 = 1e-3;
/// Halvings of the search for a cell's new radius.
const HALVINGS: usize = 24;
/// The least turn between two standing tools that are both read, as the
/// distance between their unit poses (about a degree).
const APART_POSE: f64 = 0.02;
/// Two poses closer than this are one pose (a unit vector's component).
const SAME_POSE: f64 = 1e-9;

/// What one earlier operation of the setup cut: its moves (tips, the
/// pose modal) and the cutting part of its tool.
#[derive(Clone, Debug, PartialEq)]
pub struct PriorCut {
    pub moves: Vec<Move>,
    /// The cutting radius.
    pub radius: f64,
    /// The corner's radius: 0 for a flat end, the radius for a ball.
    pub corner: f64,
    /// The cutting length, from the tip.
    pub flute_len: f64,
}

/// One convex piece of the tool about its axis, read small by [`SURE`].
#[derive(Clone, Copy)]
enum Piece {
    /// Between two heights over the tip, within a radius.
    Cylinder { h0: f64, h1: f64, r: f64 },
    /// About the point of the axis at a height over the tip.
    Sphere { h: f64, r: f64 },
}

/// A tool moved from the tip `a` by `d` under the one pose `n`.
struct Sweep<'a> {
    a: Point3,
    d: Point3,
    n: Point3,
    pieces: &'a [Piece],
}

/// A motion with the envelope rows and columns it can reach (`None`: the
/// whole turn).
struct Reach<'a> {
    sweep: Sweep<'a>,
    rows: (usize, usize),
    cols: Option<(isize, isize)>,
}

fn pieces(c: &PriorCut) -> Vec<Piece> {
    let sane = |x: f64| x.is_finite() && x >= 0.0;
    if !(sane(c.radius) && sane(c.corner) && sane(c.flute_len) && c.corner <= c.radius * (1.0 + 1e-9)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let r = c.radius - SURE;
    let (h0, h1) = (c.corner.max(SURE), c.flute_len - SURE);
    if r > 0.0 && h1 > h0 {
        out.push(Piece::Cylinder { h0, h1, r });
    }
    let flat = c.radius - c.corner - SURE;
    if flat > 0.0 && c.corner > SURE && h1 > SURE {
        out.push(Piece::Cylinder { h0: SURE, h1, r: flat });
    }
    // The ball: its whole sphere counts only where the flute covers it.
    if r > 0.0 && c.corner >= c.radius * (1.0 - 1e-9) && c.flute_len >= 2.0 * c.radius {
        out.push(Piece::Sphere { h: c.radius, r });
    }
    out
}

/// Narrows `t` to where `lo <= x - t dx <= hi`; false when it is empty.
fn slab(t: &mut (f64, f64), x: f64, dx: f64, lo: f64, hi: f64) -> bool {
    if dx.abs() <= 1e-12 {
        return x >= lo && x <= hi;
    }
    let (p, q) = ((x - hi) / dx, (x - lo) / dx);
    *t = (t.0.max(p.min(q)), t.1.min(p.max(q)));
    t.0 <= t.1
}

/// Narrows `t` to where `|u - t du| <= r`; false when it is empty.
fn disc(t: &mut (f64, f64), u: Point3, du: Point3, r: f64) -> bool {
    let (a, b, c) = (du.dot(du), u.dot(du), u.dot(u) - r * r);
    if a <= 1e-18 {
        return c <= 0.0;
    }
    let q = b * b - a * c;
    if q.is_nan() || q < 0.0 {
        return false;
    }
    let q = q.sqrt();
    *t = (t.0.max((b - q) / a), t.1.min((b + q) / a));
    t.0 <= t.1
}

fn along(p: Point3, n: Point3, h: f64) -> Point3 {
    Point3::new(p.x + n.x * h, p.y + n.y * h, p.z + n.z * h)
}

impl Sweep<'_> {
    /// Whether the tool stood over `p` at some moment of the motion.
    fn holds(&self, p: Point3) -> bool {
        let w = sub(p, self.a);
        let (h, dh) = (w.dot(self.n), self.d.dot(self.n));
        let (u, du) = (along(w, self.n, -h), along(self.d, self.n, -dh));
        self.pieces.iter().any(|piece| {
            let mut t = (0.0, 1.0);
            match *piece {
                Piece::Cylinder { h0, h1, r } => slab(&mut t, h, dh, h0, h1) && disc(&mut t, u, du, r),
                Piece::Sphere { h, r } => disc(&mut t, along(w, self.n, -h), self.d, r),
            }
        })
    }
}

/// The unit pose of `a`; `None` where it states no direction.
fn pose(a: [f64; 3]) -> Option<Point3> {
    super::unit(Point3::new(a[0], a[1], a[2]))
}

fn same(a: Point3, b: Point3) -> bool {
    let d = sub(a, b);
    d.x.abs().max(d.y.abs()).max(d.z.abs()) <= SAME_POSE
}

/// The straight motions of `moves` that surely cut, `(from, to, pose)`:
/// each cutting move under one pose, and the tool standing at the known
/// ends of every other one. Of those standing tools, one nearer than
/// `apart` to the last one kept, and turned less than [`APART_POSE`] from it, is left out: it
/// would add next to nothing, and less removed is always safe.
fn motions(moves: &[Move], apart: f64) -> Vec<(Point3, Point3, Point3)> {
    let mut out = Vec::new();
    let posed = moves.iter().any(|m| m.axis.is_some());
    let mut held = (!posed).then(|| Point3::new(0.0, 0.0, 1.0));
    let mut at: Option<Point3> = None;
    let mut last: Option<(Point3, Point3)> = None;
    let mut stand = |out: &mut Vec<(Point3, Point3, Point3)>, p: Point3, n: Point3| {
        let far = |a: Point3, b: Point3, by: f64| {
            let d = sub(a, b);
            d.dot(d).sqrt() > by
        };
        if last.is_none_or(|(q, k)| far(p, q, apart) || far(n, k, APART_POSE)) {
            last = Some((p, n));
            out.push((p, p, n));
        }
    };
    for m in moves {
        let to = match m.axis {
            Some(a) => pose(a),
            None => held,
        };
        let start = at.filter(|p| *p == m.from).and(held);
        if m.kind != MoveKind::Rapid && m.is_finite() {
            match (start, to) {
                (Some(a), Some(b)) if m.rotary.is_none() && same(a, b) => {
                    out.extend(m.segments3(ARC_FIT_TOL).into_iter().map(|(p, q)| (p, q, b)));
                }
                (a, b) => {
                    if let Some(a) = a {
                        stand(&mut out, m.from, a);
                    }
                    if let Some(b) = b {
                        stand(&mut out, m.to, b);
                    }
                }
            }
        }
        (held, at) = (to, Some(m.to));
    }
    out
}

impl StockField {
    /// Lowers each cell by what `cuts` surely removed, never more than
    /// `reach` under the stock mesh's own radius there. The number of
    /// `cuts` that lowered a cell.
    ///
    /// # Errors
    /// Only a cancelled generation.
    pub(in crate::multiaxis) fn carve(&mut self, cuts: &[PriorCut], reach: f64) -> Result<usize, GenError> {
        if !(reach.is_finite() && reach > 0.0) || cuts.is_empty() {
            return Ok(0);
        }
        let floor: Vec<f64> = self.m.iter().map(|m| (m - reach).max(0.0)).collect();
        let dt = std::f64::consts::TAU / TURN_CELLS as f64;
        // A cell's own edges, a hair wider than the cell.
        let edges: Vec<[(f64, f64); 2]> = (0..TURN_CELLS)
            .map(|c| [c as f64 * dt - 1e-9, (c + 1) as f64 * dt + 1e-9].map(crate::det_trig::sin_cos))
            .collect();
        let bulge = 1.0 / crate::det_trig::sin_cos(0.5 * dt + 1e-9).1;
        let mut used = 0;
        for cut in cuts {
            let pieces = pieces(cut);
            if pieces.is_empty() {
                continue;
            }
            let sweeps: Vec<Reach<'_>> = motions(&cut.moves, 0.125 * cut.radius)
                .into_iter()
                .filter_map(|(a, b, n)| self.reach_of(Sweep { a, d: sub(b, a), n, pieces: &pieces }, cut.radius, cut.flute_len))
                .collect();
            // The rows share nothing, and each reads the motions in their
            // order: the result is the serial one.
            let rows: Vec<usize> = (0..self.nv).collect();
            let done = crate::parallel::map_parts(&rows, |&row| {
                crate::cancel::check_inner()?;
                let span = row * TURN_CELLS..(row + 1) * TURN_CELLS;
                let mut cells = self.m[span.clone()].to_vec();
                let mut lowered = false;
                for q in sweeps.iter().filter(|q| (q.rows.0..=q.rows.1).contains(&row)) {
                    lowered |= self.cut_row(q, row, &mut cells, &floor[span.clone()], &edges, bulge);
                }
                Ok((cells, lowered))
            })?;
            let lowered = done.iter().any(|(_, l)| *l);
            self.m = done.into_iter().flat_map(|(cells, _)| cells).collect();
            used += usize::from(lowered);
        }
        self.top = self.m.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Ok(used)
    }

    /// The rows and columns a motion can reach; `None` where it stays
    /// clear of the stock.
    fn reach_of<'a>(&self, s: Sweep<'a>, r: f64, len: f64) -> Option<Reach<'a>> {
        let b = along(s.a, s.d, 1.0);
        let ends = [s.a, b, along(s.a, s.n, len), along(b, s.n, len)].map(|p| self.develop(p));
        let q = ends.map(|(q, _)| q);
        let near = hull_dist(&q);
        if !near.is_finite() || near - r > self.top {
            return None;
        }
        let (vl, vh) = ends.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (_, v)| (l.min(*v), h.max(*v)));
        if vh + r < self.v0 || vl - r > self.v0 + self.dv * self.nv as f64 {
            return None;
        }
        let rows = self.rows(vl - r, vh + r)?;
        let cols = if near > r { arc(&q, (r / near).min(1.0).asin()) } else { None };
        Some(Reach { sweep: s, rows, cols })
    }

    /// One motion's cut of the row `row`, its cells `m` and their floors;
    /// whether it lowered one.
    fn cut_row(&self, q: &Reach<'_>, row: usize, m: &mut [f64], floor: &[f64], edges: &[[(f64, f64); 2]], bulge: f64) -> bool {
        let v = [self.v0 + row as f64 * self.dv - 1e-9, self.v0 + (row + 1) as f64 * self.dv + 1e-9];
        let mut lowered = false;
        for (_, col) in self.cells((row, row), q.cols) {
            let (top, low) = (m[col], floor[col]);
            if !(top.is_finite() && top - STEP > low) {
                continue;
            }
            // The cell's four edge lines at the radius `rho`, all inside.
            let inside = |rho: f64| {
                edges[col].iter().all(|&(sin, cos)| {
                    v.iter().all(|&v| {
                        let p = along(along(along(self.o, self.dir, v), self.e1, rho * cos), self.e2, rho * sin);
                        q.sweep.holds(p)
                    })
                })
            };
            let mut good = top - STEP;
            if !(inside(good) && inside(top * bulge)) {
                continue;
            }
            if inside(low) {
                good = low;
            } else {
                let mut bad = low;
                for _ in 0..HALVINGS {
                    let mid = 0.5 * (good + bad);
                    if inside(mid) { good = mid } else { bad = mid }
                }
            }
            m[col] = good;
            lowered = true;
        }
        lowered
    }
}

#[cfg(test)]
#[path = "rotary_ladder_carve_tests.rs"]
mod tests;
