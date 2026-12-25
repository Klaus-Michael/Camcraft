//! The engagement law of the load stage (K3, #4026): the in-process stock
//! as a raster of the stage's stock reader, and the radial engagement ae/D
//! of each cut, read in the cut order on the stock that the earlier cuts
//! leave. Every mode of the stage reads with this one law (record "Stage 3",
//! invariant 3).
//! Provenance: the contact angle phi of the cutting edge and the radial
//! engagement ae/D = (1 - cos phi) / 2 (Altintas, "Manufacturing
//! Automation", 2000, ch. 2; Stori & Wright 2000, the engagement on the
//! in-process stock); the stock as a raster of material cells, read at
//! the rim of the swept disc, as in Choy & Chan (Computer-Aided Design 35,
//! 2003) and our own design record (`RECOMMENDED.md`, `## #4024`). Each
//! cell holds 8 x 8 sub-cells, cleared only where the whole sub-cell is in
//! the tool disc, and the read follows the edge between its degree points,
//! so a sliver of any width between two cuts is kept and read (#4615,
//! #4636). The disc and the read use `sqrt` and a fixed rotation table, so
//! the raster is the same on each platform.

use crate::guide::Curve;
use crate::load::StockRead;
use crate::verdict::{Refusal, Stage};
use crate::{Point2, Region};

/// The raster cells across one tool radius.
const CELLS_PER_R: f64 = 20.0;
/// The most raster cells of one read: a coarser cell above it.
const MAX_CELLS: f64 = 4.0e6;
/// The most memory of one raster (bytes): one word for each of `MAX_CELLS`
/// cells, 32 MB. [`read`] holds one copy more; [`read_into`] holds none.
const MAX_RASTER_BYTES: usize = MAX_CELLS as usize * std::mem::size_of::<u64>();
/// The reads along a cut across one tool radius.
pub(super) const SAMPLES_PER_R: f64 = 8.0;
/// The sub-cells along one side of a cell: bit `8 * row + column` of a cell.
const SUB: usize = 8;
/// A cell that is all material.
const FULL: u64 = u64::MAX;
/// cos and sin of 1 degree, the step of the rotation table.
const COS_1: f64 = 0.999_847_695_156_391_3;
const SIN_1: f64 = 0.017_452_406_437_283_51;
/// cos and sin of 0..=180 degrees, made by rotation in steps of one degree:
/// only `*`, `+` and `-`, so each platform gets the same table (#4606).
static TRIG: [(f64, f64); 181] = trig();

const fn trig() -> [(f64, f64); 181] {
    let mut t = [(1.0, 0.0); 181];
    let mut k = 1;
    while k < 181 {
        let (c, s) = t[k - 1];
        t[k] = (c * COS_1 - s * SIN_1, s * COS_1 + c * SIN_1);
        k += 1;
    }
    t
}

/// cos and sin of `deg` degrees for `deg` in -180..=180 (clamped).
fn cos_sin(deg: i32) -> (f64, f64) {
    let (c, s) = TRIG
        .get(deg.unsigned_abs().min(180) as usize)
        .copied()
        .unwrap_or((1.0, 0.0));
    if deg < 0 { (c, -s) } else { (c, s) }
}

/// The steps `k` in `0..n` that lie whole in `lo..=hi`: `lo <= k` and
/// `k + 1 <= hi`. `None` when there is none or a bound is not finite.
fn inside(lo: f64, hi: f64, n: usize) -> Option<(usize, usize)> {
    within(lo.ceil(), hi.floor() - 1.0, n)
}

/// The steps `k` in `0..n` that `lo..=hi` touches, or `None` as [`inside`].
fn touched(lo: f64, hi: f64, n: usize) -> Option<(usize, usize)> {
    within(lo.floor(), hi.floor(), n)
}

/// The whole numbers from `a` to `b`, cut to `0..n`.
fn within(a: f64, b: f64, n: usize) -> Option<(usize, usize)> {
    let top = n.checked_sub(1)? as f64;
    (a.is_finite() && b.is_finite() && b >= 0.0 && a <= top && a <= b)
        .then(|| (a.max(0.0) as usize, b.min(top) as usize))
}

/// The cell side for a stock box of `w` x `t` and a tool of radius `r`:
/// `r / CELLS_PER_R`, or larger so that the box has at most `MAX_CELLS`
/// cells. [`count`] gives at most `w / h + 2` cells on a side, and
/// `(w / h + 2) (t / h + 2) <= M` holds from the positive root of
/// `(M - 4) h^2 - 2 (w + t) h - w t = 0` up.
fn cell_side(w: f64, t: f64, r: f64) -> f64 {
    let (m, p) = (MAX_CELLS - 4.0, w + t);
    (r / CELLS_PER_R).max((p + (p * p + m * w * t).sqrt()) / m)
}

/// Refusal reason: the stock raster cannot be made for the region.
pub const NO_RASTER: &str =
    "the load stage cannot make a stock raster: the cutter-centre area is empty or out of range";

/// The in-process stock: material cells of side `h` from `(x0, y0)`.
#[derive(Clone, Debug)]
pub(crate) struct Stock {
    x0: f64,
    y0: f64,
    h: f64,
    nx: usize,
    ny: usize,
    /// One word for each cell: a set bit is a sub-cell of material.
    cells: Vec<u64>,
}

/// One read of a cut: the curve's index, the place and the engagement.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Read {
    pub curve: usize,
    pub at: Point2,
    pub load: f64,
}

/// A count of cells along one side, or `None` when it is not finite or too large.
fn count(span: f64, h: f64) -> Option<usize> {
    let n = (span / h).ceil() + 1.0;
    (n.is_finite() && (1.0..=MAX_CELLS).contains(&n)).then_some(n as usize)
}

impl Stock {
    /// The raster of the stock round `center` (the cutter-centre area) for
    /// a tool of radius `r`: each cell is material where `reader` says so.
    /// A cell that the reader does not know is material: the read can then
    /// only be too high, never too low.
    pub fn new(center: &Region, reader: &dyn StockRead, r: f64) -> Result<Self, Refusal> {
        let (lo, hi) = center
            .bounds()
            .ok_or(Refusal::new(Stage::Load, NO_RASTER))?;
        Self::over(lo, hi, reader, r)
    }

    /// The raster of the box from `lo` to `hi`, grown by the tool diameter
    /// on each side, as [`Stock::new`] makes it.
    pub fn over(lo: Point2, hi: Point2, reader: &dyn StockRead, r: f64) -> Result<Self, Refusal> {
        let bad = || Refusal::new(Stage::Load, NO_RASTER);
        let m = 2.0 * r;
        let (w, t) = ((hi.x - lo.x) + 2.0 * m, (hi.y - lo.y) + 2.0 * m);
        let h = cell_side(w, t, r);
        if !(h.is_finite() && h > 0.0) {
            return Err(bad());
        }
        let (nx, ny) = (count(w, h).ok_or_else(bad)?, count(t, h).ok_or_else(bad)?);
        let fits = |n: &usize| n.saturating_mul(std::mem::size_of::<u64>()) <= MAX_RASTER_BYTES;
        let all = nx.checked_mul(ny).filter(fits).ok_or_else(bad)?;
        let mut s = Self {
            x0: lo.x - m,
            y0: lo.y - m,
            h,
            nx,
            ny,
            cells: Vec::with_capacity(all),
        };
        for j in 0..ny {
            for i in 0..nx {
                let c = s.centre(i, j);
                s.cells.push(if reader.material_at(c).unwrap_or(true) {
                    FULL
                } else {
                    0
                });
            }
        }
        for l in reader.boundary() {
            s.mark(l.points());
        }
        Ok(s)
    }

    /// Marks as material each cell that the closed ring `pts` touches, so
    /// that a strip narrower than one cell is not lost between the cell
    /// centres (#4555). Each edge is cut into pieces at most one cell long,
    /// and each cell that the box of a piece touches is marked: a cell is
    /// material when any part of it can hold material. A cell that only
    /// touches the boundary from the empty side is marked too; the read
    /// can then only be too high, never too low.
    fn mark(&mut self, pts: &[Point2]) {
        let Some(&first) = pts.first() else { return };
        let mut a = first;
        for &b in pts.iter().skip(1).chain(std::iter::once(&first)) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            if len.is_finite() {
                let n = (len / self.h).ceil().clamp(1.0, MAX_CELLS) as usize;
                for k in 0..n {
                    let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                    let p = Point2::new(a.x + t0 * (b.x - a.x), a.y + t0 * (b.y - a.y));
                    let q = Point2::new(a.x + t1 * (b.x - a.x), a.y + t1 * (b.y - a.y));
                    self.mark_box(p, q);
                }
            }
            a = b;
        }
    }

    /// Marks each cell that the box of `p` and `q` touches. The box grows by
    /// a millionth of a cell, so a piece on a cell line marks both cells.
    fn mark_box(&mut self, p: Point2, q: Point2) {
        let e = 1e-6 * self.h;
        let span = |lo: f64, hi: f64, v0: f64, n: usize| {
            let a = ((lo - e - v0) / self.h).floor();
            let b = ((hi + e - v0) / self.h).floor();
            let top = n.saturating_sub(1) as f64;
            (a.is_finite() && b.is_finite() && b >= 0.0 && a <= top).then(|| (a.max(0.0) as usize, b.min(top) as usize))
        };
        let (Some((i0, i1)), Some((j0, j1))) = (
            span(p.x.min(q.x), p.x.max(q.x), self.x0, self.nx),
            span(p.y.min(q.y), p.y.max(q.y), self.y0, self.ny),
        ) else {
            return;
        };
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(k) = self.cells.get_mut(j.saturating_mul(self.nx).saturating_add(i)) {
                    *k = FULL;
                }
            }
        }
    }

    /// The side of a raster cell (mm). The pins of #4555 and #4615 read it;
    /// a non-test build has no caller.
    #[cfg(test)]
    pub(crate) fn cell_size(&self) -> f64 {
        self.h
    }

    fn centre(&self, i: usize, j: usize) -> Point2 {
        Point2::new(
            self.x0 + (i as f64 + 0.5) * self.h,
            self.y0 + (j as f64 + 0.5) * self.h,
        )
    }

    /// Material at `p`: the sub-cell that holds `p` is set; off the raster, none.
    fn material(&self, p: Point2) -> bool {
        let s = self.h / SUB as f64;
        let (fx, fy) = ((p.x - self.x0) / s, (p.y - self.y0) / s);
        if !(fx >= 0.0 && fy >= 0.0 && fx.is_finite() && fy.is_finite()) {
            return false;
        }
        self.bit(fx as usize, fy as usize)
    }

    /// Material in the sub-cell of column `u` and row `v`; off the raster, none.
    fn bit(&self, u: usize, v: usize) -> bool {
        let (i, j) = (u / SUB, v / SUB);
        if i >= self.nx || j >= self.ny {
            return false;
        }
        let bit = (v % SUB) * SUB + u % SUB;
        self.cells
            .get(j.saturating_mul(self.nx).saturating_add(i))
            .is_some_and(|w| (w >> bit) & 1 == 1)
    }

    /// Material in a sub-cell that the segment from `a` to `b` touches: the
    /// rows of the part of the segment over each sub-column in turn.
    fn crosses(&self, a: Point2, b: Point2) -> bool {
        let s = self.h / SUB as f64;
        let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
        let (ax, ay) = ((a.x - self.x0) / s, (a.y - self.y0) / s);
        let (bx, by) = ((b.x - self.x0) / s, (b.y - self.y0) / s);
        let (cols, rows) = (self.nx.saturating_mul(SUB), self.ny.saturating_mul(SUB));
        let y_at = |x: f64| ay + (by - ay) * ((x.clamp(ax, bx) - ax) / (bx - ax));
        let Some((u0, u1)) = touched(ax, bx, cols) else {
            return false;
        };
        (u0..=u1).any(|u| {
            let (p, q) = if bx > ax {
                (y_at(u as f64), y_at(u as f64 + 1.0))
            } else {
                (ay, by)
            };
            touched(p.min(q), p.max(q), rows).is_some_and(|(v0, v1)| (v0..=v1).any(|v| self.bit(u, v)))
        })
    }

    /// Clears each sub-cell that lies whole within `r` of `c` (the tool
    /// disc), one sub-cell row at a time: the disc is convex, so the shorter
    /// of its chords on the two edges of the row holds the whole sub-cells.
    /// A sub-cell that the disc only cuts keeps its material. So each place
    /// outside all discs stays material, and the read is too high by at most
    /// one sub-cell at the rim of a cut, never too low (#4636).
    fn clear(&mut self, c: Point2, r: f64) {
        let s = self.h / SUB as f64;
        let (rows, cols) = (self.ny.saturating_mul(SUB), self.nx.saturating_mul(SUB));
        let Some((q0, q1)) = inside((c.y - r - self.y0) / s, (c.y + r - self.y0) / s, rows) else {
            return;
        };
        for q in q0..=q1 {
            let low = self.y0 + q as f64 * s - c.y;
            let dy = low.abs().max((low + s).abs());
            let w2 = r * r - dy * dy;
            if w2.is_nan() || w2 < 0.0 {
                continue;
            }
            let w = w2.sqrt();
            let Some((a, b)) = inside((c.x - w - self.x0) / s, (c.x + w - self.x0) / s, cols) else {
                continue;
            };
            let (j, row) = (q / SUB, (q % SUB) * SUB);
            for i in a / SUB..=b / SUB {
                let (lo, hi) = (a.max(i * SUB) - i * SUB, b.min(i * SUB + SUB - 1) - i * SUB);
                let bits = (0xFFu64 >> (SUB - 1 - (hi - lo))) << lo << row;
                if let Some(k) = self
                    .cells
                    .get_mut(j.saturating_mul(self.nx).saturating_add(i))
                {
                    *k &= !bits;
                }
            }
        }
    }

    /// ae/D at `c` for the unit motion direction `d`, after the tool disc
    /// at `c` is cleared: the contact angle is the part of the front half
    /// of the cutting edge (one read for each degree, three quarters of a
    /// cell outside the edge) that has material beside it. A read inside
    /// the edge would miss the side of the arc that the disc of the read
    /// before has just cleared, and read too low. A sliver can lie between
    /// two points that see no material: the edge between them is then read
    /// too, and material there counts as one degree (#4636).
    fn engagement(&self, c: Point2, d: Point2, r: f64) -> f64 {
        let n = Point2::new(-d.y, d.x);
        let edge = r + 0.75 * self.h;
        let mut touch = 0;
        let mut air: Option<Point2> = None;
        for deg in -90i32..=90 {
            let (cs, sn) = cos_sin(deg);
            let (a, b) = (cs * edge, sn * edge);
            let p = Point2::new(c.x + a * d.x + b * n.x, c.y + a * d.y + b * n.y);
            let here = self.material(p);
            if here || air.is_some_and(|q| self.crosses(q, p)) {
                touch += 1;
            }
            air = (!here).then_some(p);
        }
        let (cos_phi, _) = cos_sin(touch);
        ((1.0 - cos_phi) / 2.0).clamp(0.0, 1.0)
    }

    /// The least ae/D that this raster reads as full width for a tool of
    /// radius `r`: the contact angle of the whole front half, less one cell
    /// at each end of it (a cell is `h / r` radians of the edge, and the
    /// raster cannot place the end of the contact arc more finely). It is
    /// the resolution of the read, not a limit of the load.
    pub fn full_width(&self, r: f64) -> f64 {
        let cell = if r > 0.0 {
            (self.h / r).clamp(0.0, std::f64::consts::FRAC_PI_2)
        } else {
            0.0
        };
        ((1.0 + (2.0 * cell).cos()) / 2.0).clamp(0.0, 1.0)
    }
}

/// The places of a curve at most `step` apart, each with its unit
/// direction; a closed curve runs back to its start, which is not read twice.
pub(crate) fn samples(c: &Curve, step: f64) -> Vec<(Point2, Point2)> {
    let mut line: Vec<Point2> = c.pts().iter().map(|p| p.at()).collect();
    if c.closed()
        && let Some(&f) = line.first()
    {
        line.push(f);
    }
    places(&line, c.closed(), step)
}

/// The places of the polyline `line` at most `step` apart, each with its
/// unit direction. The last point is a place too, but for a `closed` line
/// (it is the first point again).
fn places(line: &[Point2], closed: bool, step: f64) -> Vec<(Point2, Point2)> {
    let mut out = Vec::new();
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b.x - a.x).hypot(b.y - a.y);
        if !(len > 0.0 && len.is_finite()) {
            continue;
        }
        let d = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
        let n = (len / step).ceil().clamp(1.0, 1e6) as usize;
        for k in 0..n {
            let t = k as f64 / n as f64;
            out.push((Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)), d));
        }
    }
    if !closed && let (Some(&(_, d)), Some(&p)) = (out.last(), line.last()) {
        out.push((p, d));
    }
    out
}

/// One line of a walk of the tool centre at depth (a closed cut repeats
/// its start): a cut clears the stock; a link clears it and is read.
pub(crate) struct Walk {
    pub line: Vec<Point2>,
    pub link: bool,
}

/// Walks `lines` in order on the stock `s`: the tool disc at each place
/// is cleared, and at each place of a link the material beside its edge is
/// read, as [`read`] reads a cut (`curve` is the index of the line).
pub(crate) fn read_walk(mut s: Stock, lines: &[Walk], r: f64) -> Vec<Read> {
    let mut out = Vec::new();
    for (i, w) in lines.iter().enumerate() {
        for (p, d) in places(&w.line, false, r / SAMPLES_PER_R) {
            s.clear(p, r);
            if w.link {
                out.push(Read {
                    curve: i,
                    at: p,
                    load: s.engagement(p, d, r),
                });
            }
        }
    }
    out
}

/// Reads each curve of `curves` in order on a copy of `stock`: the tool
/// disc at each place is cleared, then the material beside its edge is read.
/// A caller that reads its raster one time uses [`read_into`].
pub(crate) fn read(stock: &Stock, curves: &[Curve], r: f64) -> Vec<Read> {
    read_into(stock.clone(), curves, r)
}

/// [`read`] on `s` itself, with no copy of the raster.
pub(crate) fn read_into(mut s: Stock, curves: &[Curve], r: f64) -> Vec<Read> {
    let mut out = Vec::new();
    for (i, c) in curves.iter().enumerate() {
        for (p, d) in samples(c, r / SAMPLES_PER_R) {
            s.clear(p, r);
            out.push(Read {
                curve: i,
                at: p,
                load: s.engagement(p, d, r),
            });
        }
    }
    out
}

#[cfg(test)]
#[path = "law_tests.rs"]
mod law_tests;
