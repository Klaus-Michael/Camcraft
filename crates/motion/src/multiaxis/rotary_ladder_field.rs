//! The stepdown's air test read station by station (#7574): the setup
//! stock's radius about the axis as an upper envelope over (azimuth,
//! station) cells, and the swept tool - ball, flute, shank and holder -
//! read against it in pieces, not the station point.
//!
//! The envelope. Each stock triangle is stamped over the cells its own
//! footprint covers with its farthest vertex's radius (radius about a
//! line is convex, so a triangle's farthest point is a vertex). The
//! footprint is exact: the triangle's station range, and its azimuth
//! range - the arc its three vertices span, or the whole turn when its
//! shadow across the axis holds or touches the axis - padded by one
//! cell each way against float noise. A point of a CLOSED stock lies
//! inside it, so the ray out from the axis through that point leaves
//! the stock through a triangle at the point's own azimuth and station,
//! farther out: no stock point stands above its cell's envelope. An
//! open mesh proves nothing of the kind, so it builds no envelope and
//! the ladder keeps its enclosing cylinder (the caller says so). A
//! station past the stock's ends reads its end row: more than stands
//! there, never less.
//!
//! The whole triangle's farthest vertex, never the triangle clipped to
//! the cell: a stock mesh is often a chord polygon of a round (the
//! app's cylinder stock is), and the true bar stands at its vertices'
//! radius all across a facet, past the flat facet itself. Read by its
//! vertices, per triangle, the mesh is read as #7470 read it whole, and
//! a round blank reads its own radius in every cell. So a flat face (a
//! box's, a hex's) reads its far corner across its own azimuth span: a
//! box or hex blank gains only where its mesh is finer than its faces.
//!
//! The swept tool. A move between the ball centres `a` and `b`, under
//! the frame's cut poses `na`, `nb` there (`rotary_flow_frame::tool_axis`),
//! leans at most `lean` (the lead plus the lag) off each at either end,
//! and the controller moves its tip on the chord and blends its pose
//! between the two (the swept-ball guard's own law of the controller).
//! A point at height `t` over the ball centre then stands
//! within `(r + t) (1 - cos(turn / 2)) + 2 |t| sin(lean / 2)` of the
//! segment from `a + t na` to `b + t nb` (`turn` the pose's own turn,
//! the frame's plus twice the lean - the swept-ball guard's drift law
//! read at the height), and the tool's cross-section there adds its
//! radius. So each piece `[t0, t1]` of the tool lies within that much
//! (read at its highest `t` and its farthest `|t|`) of the hull of the
//! four points; its shadow across the
//! axis stands outside the hull's distance from the axis less that, at
//! the hull's azimuths widened by `asin(e / d)`, over the hull's
//! stations widened by `e`. A piece is clear when its lowest radius
//! stands outside the highest envelope cell of its footprint by
//! [`MARGIN`]; a move is air when every piece is. The ball is the piece
//! at `t = 0`, the existing test's own bound.
//!
//! Provenance: radial (developed) rest-material reading of turned work
//! from public 4-axis CAM literature, as `sim::verify::rotary` reads it;
//! the bounds are elementary vector geometry. Our own composition. No
//! vendor material consulted.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};
use crate::tools::Tool;

use super::axis::Axis;

/// The least a piece of the tool must stand outside the envelope, mm:
/// float noise on a round blank's vertices never turns a move to air.
pub(super) const MARGIN: f64 = 1e-6;

/// Azimuth cells of the envelope (half a degree).
const TURN_CELLS: usize = 720;
/// The most cells the envelope holds.
const MAX_CELLS: usize = 2_000_000;
/// The most pieces one tool is read in.
const MAX_PIECES: usize = 256;

/// The stock's radius about the axis, bounded from above per cell.
pub(super) struct StockField {
    o: Point3,
    dir: Point3,
    e1: Point3,
    e2: Point3,
    v0: f64,
    dv: f64,
    nv: usize,
    /// Row-major `[row * TURN_CELLS + col]`; `-inf` where nothing stands.
    m: Vec<f64>,
    /// The highest cell: the stock's own farthest vertex.
    top: f64,
}

/// The tool's radius by height over the ball centre: pieces `(t0, t1,
/// radius)` from the ball up through the flute, the shank and the
/// holder, as the cutter states them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Column(Vec<(f64, f64, f64)>);

/// What the station read of one ladder holds: the envelope, the tool.
pub(super) struct StockRead {
    pub field: StockField,
    pub column: Column,
}

fn sub(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn unit(p: Point3) -> Option<Point3> {
    let n = p.dot(p).sqrt();
    (n.is_finite() && n > 1e-12).then(|| Point3::new(p.x / n, p.y / n, p.z / n))
}

fn cross(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

/// Whether every edge of `stock` is shared by exactly two triangles,
/// read on the vertices' exact bits: the closed surface the envelope's
/// ray argument stands on.
pub(super) fn closed(stock: &[Triangle]) -> bool {
    let key = |p: Point3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut edges: HashMap<([u64; 3], [u64; 3]), u32> = HashMap::with_capacity(stock.len() * 3);
    for t in stock {
        for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (kp, kq) = (key(p), key(q));
            if kp == kq {
                return false; // a degenerate edge closes nothing
            }
            *edges.entry(if kp < kq { (kp, kq) } else { (kq, kp) }).or_insert(0) += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|&n| n == 2)
}

impl StockField {
    /// The envelope of a closed, finite `stock` about `ax`; `None` for
    /// anything else (the ladder then reads the enclosing cylinder).
    pub(super) fn build(ax: &Axis, stock: &[Triangle]) -> Option<Self> {
        let dir = unit(ax.dir)?;
        let seed = if dir.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
        let e1 = unit(cross(dir, seed))?;
        let e2 = cross(dir, e1);
        if !(stock.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) && closed(stock)) {
            return None;
        }
        let mut f = StockField { o: ax.origin, dir, e1, e2, v0: 0.0, dv: 1.0, nv: 1, m: Vec::new(), top: f64::NEG_INFINITY };
        let (mut lo, mut hi, mut top) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
        for t in stock {
            for p in [t.a, t.b, t.c] {
                let (q, v) = f.develop(p);
                lo = lo.min(v);
                hi = hi.max(v);
                top = top.max(q.0.hypot(q.1));
            }
        }
        let len = hi - lo;
        if !(len.is_finite() && top.is_finite() && top > 0.0) {
            return None;
        }
        let cell = (std::f64::consts::TAU * top / TURN_CELLS as f64).max(len / (MAX_CELLS / TURN_CELLS) as f64);
        f.nv = ((len / cell).ceil() as usize).clamp(1, MAX_CELLS / TURN_CELLS);
        f.v0 = lo;
        f.dv = (len / f.nv as f64).max(1e-9);
        f.m = vec![f64::NEG_INFINITY; f.nv * TURN_CELLS];
        for t in stock {
            f.stamp(t);
        }
        f.top = f.m.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        f.top.is_finite().then_some(f)
    }

    /// A point's shadow across the axis (in `e1`, `e2`) and its station.
    fn develop(&self, p: Point3) -> ((f64, f64), f64) {
        let d = sub(p, self.o);
        ((d.dot(self.e1), d.dot(self.e2)), d.dot(self.dir))
    }

    /// The rows `[r0, r1]` of the stations `vl ..= vh`, padded by one
    /// row and clamped to the envelope: a station past the stock's ends
    /// reads its end row (more stock than stands there, never less).
    /// `None` where a station is not a number.
    fn rows(&self, vl: f64, vh: f64) -> Option<(usize, usize)> {
        let last = self.nv.saturating_sub(1) as isize;
        let r0 = index((vl - self.v0) / self.dv, -1, last + 1)?;
        let r1 = index((vh - self.v0) / self.dv, -1, last + 1)?;
        Some(((r0 - 1).clamp(0, last) as usize, (r1 + 1).clamp(0, last) as usize))
    }

    /// The columns `[c0, c1]` (unwrapped; `None`: the whole turn) of the
    /// azimuths `ref + lo ..= ref + hi`, padded by one cell.
    fn cols(a0: f64, lo: f64, hi: f64) -> Option<(isize, isize)> {
        let dt = std::f64::consts::TAU / TURN_CELLS as f64;
        if !(a0.is_finite() && lo.is_finite() && hi.is_finite()) || hi - lo >= std::f64::consts::TAU - 4.0 * dt {
            return None;
        }
        // Any azimuth past two turns either way is already the whole
        // turn: clamp there before the padding.
        let n = 2 * TURN_CELLS as isize;
        Some((index((a0 + lo) / dt, -n, n)? - 1, index((a0 + hi) / dt, -n, n)? + 1))
    }

    /// Stamps the triangle's farthest vertex over its footprint.
    fn stamp(&mut self, t: &Triangle) {
        let pts = [t.a, t.b, t.c].map(|p| self.develop(p));
        let r = pts.iter().map(|((x, y), _)| x.hypot(*y)).fold(0.0, f64::max);
        let (vl, vh) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (_, v)| (l.min(*v), h.max(*v)));
        let q = pts.map(|(q, _)| q);
        let cols = if hull_dist(&q) <= 1e-9 * (1.0 + r) { None } else { arc(&q, 0.0) };
        // Every row where a station is not a number (`build` admits only
        // finite vertices, so never): the safe side.
        let rows = self.rows(vl, vh).unwrap_or((0, self.nv.saturating_sub(1)));
        for (row, col) in self.cells(rows, cols) {
            let m = &mut self.m[row * TURN_CELLS + col];
            *m = m.max(r);
        }
    }

    /// The cells `(row, column)` of the rows `rows` (from [`Self::rows`])
    /// and the columns `cols` (wrapped; `None`: every column).
    fn cells(&self, rows: (usize, usize), cols: Option<(isize, isize)>) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (r0, r1) = rows;
        let n = TURN_CELLS as isize;
        let (c0, c1) = cols.map_or((0, n - 1), |(a, b)| (a, b.min(a + n - 1)));
        (r0..=r1).flat_map(move |row| (c0..=c1).map(move |c| (row, c.rem_euclid(n) as usize)))
    }

    /// The highest cell over the rows and columns given.
    fn peak(&self, rows: (usize, usize), cols: Option<(isize, isize)>) -> f64 {
        self.cells(rows, cols).map(|(row, col)| self.m[row * TURN_CELLS + col]).fold(f64::NEG_INFINITY, f64::max)
    }

    /// The highest envelope radius the convex hull of `pts` grown by
    /// `e` could meet, and that set's lowest radius about the axis;
    /// whether the lowest stands outside the highest by [`MARGIN`].
    fn piece_clear(&self, pts: &[Point3], e: f64) -> bool {
        let dev: Vec<((f64, f64), f64)> = pts.iter().map(|p| self.develop(*p)).collect();
        let q: Vec<(f64, f64)> = dev.iter().map(|(q, _)| *q).collect();
        let d = hull_dist(&q);
        let low = d - e;
        if !(low.is_finite() && e.is_finite() && low > 0.0) {
            return false;
        }
        if low > self.top + MARGIN {
            return true;
        }
        let (vl, vh) = dev.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (_, v)| (l.min(*v), h.max(*v)));
        // A station that is not a number is never air.
        let Some(rows) = self.rows(vl - e, vh + e) else { return false };
        let cols = arc(&q, (e / d).min(1.0).asin());
        low > self.peak(rows, cols) + MARGIN
    }

    /// Whether the tool swept between the ball centres `a` and `b`
    /// (frame poses `na`, `nb`, the pose's whole turn `turn`, the lean
    /// `lean` off the frame at either end, ball radius `r`) stands
    /// outside the envelope everywhere.
    #[allow(clippy::too_many_arguments)] // one move's whole read
    pub(super) fn swept_clear(&self, col: &Column, a: Point3, b: Point3, na: [f64; 3], nb: [f64; 3], turn: f64, lean: f64, r: f64) -> bool {
        let blend = 1.0 - crate::det_trig::sin_cos(0.5 * turn).1;
        let tilt = 2.0 * crate::det_trig::sin_cos(0.5 * lean).0.abs();
        let at = |p: Point3, n: [f64; 3], t: f64| Point3::new(p.x + n[0] * t, p.y + n[1] * t, p.z + n[2] * t);
        if !self.piece_clear(&[a, b], r + r * blend) {
            return false;
        }
        col.0.iter().all(|&(t0, t1, rad)| {
            // A piece below the ball centre (a short flute's shank)
            // swings by its lowest point's height.
            let e = rad + (r + t1) * blend + t0.abs().max(t1.abs()) * tilt;
            self.piece_clear(&[at(a, na, t0), at(b, nb, t0), at(a, na, t1), at(b, nb, t1)], e)
        })
    }
}

impl Column {
    /// The real cutter's pieces over its ball centre, `r` its ball
    /// radius: the flute (the ball's radius) to the flute length, the
    /// shank, the holder, stacked from the tip as the cutter is; each
    /// cut to pieces no longer than the ball's radius (or a millimetre,
    /// or a 256th of the whole). A flute shorter than the ball's radius
    /// starts the shank below the ball centre. `None` where a length or
    /// radius is not a finite number at or above 0.
    pub(super) fn of(tool: &Tool, r: f64) -> Option<Self> {
        let parts = [
            ((tool.flute_len - r).max(0.0), r),
            (tool.shank_len, 0.5 * tool.shank_d),
            (tool.holder_len, 0.5 * tool.holder_d),
        ];
        let ok = |l: f64, w: f64| l.is_finite() && l >= 0.0 && w.is_finite() && w >= 0.0;
        if !ok(tool.flute_len, r) || !parts.iter().all(|&(l, w)| ok(l, w)) {
            return None;
        }
        let total: f64 = parts.iter().map(|(l, _)| l).sum();
        let step = r.max(1.0).max(total / MAX_PIECES as f64);
        let mut out = Vec::new();
        let mut t = (tool.flute_len - r).min(0.0);
        for (len, rad) in parts {
            let n = (len / step).ceil().max(1.0) as usize;
            for k in 0..n {
                let t1 = if k + 1 == n { t + len } else { t + len * (k + 1) as f64 / n as f64 };
                out.push((t + len * k as f64 / n as f64, t1, rad));
            }
            t += len;
        }
        Some(Column(out))
    }
}

/// The distance from the origin to the convex hull of the plane points
/// `q` (0 when the hull holds it): the least distance to a pair's
/// segment, unless a triple's triangle (of nonzero area) holds the
/// origin. The hull of up to four points is the union of its triples'
/// triangles, and an outside point's nearest hull point lies on a
/// pair's segment.
fn hull_dist(q: &[(f64, f64)]) -> f64 {
    let n = q.len();
    let side = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let (s1, s2, s3) = (side(q[i], q[j]), side(q[j], q[k]), side(q[k], q[i]));
                // A flat triple is a segment: the pairs below read it.
                let area = s1 + s2 + s3;
                if area.abs() <= 1e-12 * (1.0 + s1.abs() + s2.abs() + s3.abs()) {
                    continue;
                }
                if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
                    return 0.0;
                }
            }
        }
    }
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let d = (b.0 - a.0, b.1 - a.1);
        let dd = d.0 * d.0 + d.1 * d.1;
        let t = if dd > 0.0 { (-(a.0 * d.0 + a.1 * d.1) / dd).clamp(0.0, 1.0) } else { 0.0 };
        (a.0 + d.0 * t).hypot(a.1 + d.1 * t)
    };
    let mut best = q.iter().map(|p| p.0.hypot(p.1)).fold(f64::INFINITY, f64::min);
    for i in 0..n {
        for j in i + 1..n {
            best = best.min(seg(q[i], q[j]));
        }
    }
    best
}

/// The envelope columns of the azimuths the plane points `q` span (a
/// hull clear of the origin spans less than a half turn), widened by
/// `w` radians each way; `None` (the whole turn) where it cannot say.
fn arc(q: &[(f64, f64)], w: f64) -> Option<(isize, isize)> {
    let a0 = q.first()?.1.atan2(q[0].0);
    let pi = std::f64::consts::PI;
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for p in q {
        let mut d = p.1.atan2(p.0) - a0;
        if d > pi {
            d -= 2.0 * pi;
        } else if d < -pi {
            d += 2.0 * pi;
        }
        lo = lo.min(d);
        hi = hi.max(d);
    }
    if hi - lo >= pi || !w.is_finite() {
        return None;
    }
    StockField::cols(a0, lo - w, hi + w)
}

/// The grid index of the cell coordinate `x`, clamped to `lo..=hi`
/// BEFORE the cast, so no padding or offset after it can overflow
/// (#7955 review: a far station saturated the cast, and the padding
/// overflowed). `None` for NaN.
fn index(x: f64, lo: isize, hi: isize) -> Option<isize> {
    (!x.is_nan()).then(|| x.floor().clamp(lo as f64, hi as f64) as isize)
}

/// #7511: the envelope lowered by the cuts of earlier operations.
#[path = "rotary_ladder_carve.rs"]
mod carve;
pub use carve::PriorCut;

#[cfg(test)]
#[path = "rotary_ladder_field_tests.rs"]
mod tests;
