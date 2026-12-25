//! Implements the segment grid of the finish stage (#4895 step a6, design `docs/design/path-kernel-k0-rev3.md` 4.5): the exact distance from a point to a set of segments, and the segments near a segment, through uniform cells (the fixed-grid method of Bentley and Friedman, Data Structures for Range Searching, 1979).
//!
//! - Each segment is listed in each cell that its bounding box meets.
//! - [`Grid::dist`] visits the cells in rings about the cell of the point
//!   and stops when no unvisited cell can hold a nearer segment: the
//!   distance is exact (no sample).
//! - The cell count and the count of listed segments are bounded; above a
//!   bound the grid is not made and the caller refuses by name.

use crate::{Point2, seg_dist};

/// The most cells of one grid (the memory bound).
const MAX_CELLS: f64 = 250_000.0;
/// The most entries of the segments in the cells (the memory bound).
const MAX_ENTRIES: usize = 16_000_000;

/// Segments in uniform cells.
pub(super) struct Grid {
    segs: Vec<(Point2, Point2)>,
    x0: f64,
    y0: f64,
    h: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    /// The grid of the segments of `polys` (each a polyline; a closed
    /// polyline repeats its first point), with cells of at least `cell` mm.
    /// None when the segments are too many for the bounds, or a point is
    /// not finite.
    pub(super) fn new<'a>(polys: impl Iterator<Item = &'a [Point2]>, cell: f64) -> Option<Self> {
        let mut segs = Vec::new();
        for pl in polys {
            if pl.len() == 1 {
                segs.push((pl[0], pl[0]));
            }
            segs.extend(pl.windows(2).map(|w| (w[0], w[1])));
        }
        if segs.len() > u32::MAX as usize || !segs.iter().all(|(a, b)| crate::finite(&[a.x, a.y, b.x, b.y])) {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (a, b) in &segs {
            (x0, y0, x1, y1) = (x0.min(a.x).min(b.x), y0.min(a.y).min(b.y), x1.max(a.x).max(b.x), y1.max(a.y).max(b.y));
        }
        if segs.is_empty() {
            (x0, y0, x1, y1) = (0.0, 0.0, 0.0, 0.0);
        }
        let (w, d) = ((x1 - x0).max(0.0), (y1 - y0).max(0.0));
        let h = cell.max((w * d / MAX_CELLS).sqrt()).max(((w + d) / MAX_CELLS).max(f64::MIN_POSITIVE));
        let (nx, ny) = ((w / h).floor() + 1.0, (d / h).floor() + 1.0);
        if !(h.is_finite() && nx * ny <= 4.0 * MAX_CELLS) {
            return None;
        }
        let (nx, ny) = (nx as usize, ny as usize);
        let mut grid = Self { segs, x0, y0, h, nx, ny, cells: vec![Vec::new(); nx * ny] };
        let mut entries = 0_usize;
        for i in 0..grid.segs.len() {
            let (a, b) = grid.segs[i];
            let ((ia, ja), (ib, jb)) = (grid.cell_of(Point2::new(a.x.min(b.x), a.y.min(b.y))), grid.cell_of(Point2::new(a.x.max(b.x), a.y.max(b.y))));
            entries = entries.saturating_add((ib - ia + 1).saturating_mul(jb - ja + 1));
            if entries > MAX_ENTRIES {
                return None;
            }
            for j in ja..=jb {
                for k in ia..=ib {
                    grid.cells[j * nx + k].push(i as u32);
                }
            }
        }
        Some(grid)
    }

    /// The cell of `p`, clamped to the grid.
    fn cell_of(&self, p: Point2) -> (usize, usize) {
        let ix = ((p.x - self.x0) / self.h).floor().clamp(0.0, (self.nx - 1) as f64);
        let iy = ((p.y - self.y0) / self.h).floor().clamp(0.0, (self.ny - 1) as f64);
        (ix as usize, iy as usize)
    }

    /// The exact distance from `q` to the nearest segment (infinite for none).
    pub(super) fn dist(&self, q: Point2) -> f64 {
        if self.segs.is_empty() || !crate::finite(&[q.x, q.y]) {
            return f64::INFINITY;
        }
        let (ix, iy) = self.cell_of(q);
        // The distance from q to the grid box: a cell of ring m is at least
        // (m - 1) h plus that far from q.
        let (bx, by) = (self.x0 + self.h * self.nx as f64, self.y0 + self.h * self.ny as f64);
        let out = (self.x0 - q.x).max(q.x - bx).max(0.0).hypot((self.y0 - q.y).max(q.y - by).max(0.0));
        let mut best = f64::INFINITY;
        for m in 0..=self.nx.max(self.ny) {
            for (k, j) in self.ring(ix, iy, m) {
                for &s in &self.cells[j * self.nx + k] {
                    let (a, b) = self.segs[s as usize];
                    best = best.min(seg_dist(q, a, b));
                }
            }
            if best <= out + self.h * m as f64 {
                break;
            }
        }
        best
    }

    /// The cells of the grid at the ring `m` about the cell (`ix`, `iy`)
    /// (Chebyshev distance `m`), each one time.
    fn ring(&self, ix: usize, iy: usize, m: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let (nx, ny) = (self.nx as isize, self.ny as isize);
        let (cx, cy, m) = (ix as isize, iy as isize, m as isize);
        let inside = move |&(k, j): &(isize, isize)| k >= 0 && j >= 0 && k < nx && j < ny;
        let rows = (cx - m..=cx + m).flat_map(move |k| [(k, cy - m), (k, cy + m)].into_iter().take(if m == 0 { 1 } else { 2 }));
        let cols = (cy - m + 1..cy + m).flat_map(move |j| [(cx - m, j), (cx + m, j)]);
        rows.chain(cols.filter(move |_| m > 0)).filter(inside).map(|(k, j)| (k as usize, j as usize))
    }

    /// The segments listed in the cells that the box of `a`-`b` grown by
    /// `r` meets (a segment can come more than one time).
    pub(super) fn near(&self, a: Point2, b: Point2, r: f64) -> impl Iterator<Item = (Point2, Point2)> + '_ {
        let (i0, j0) = self.cell_of(Point2::new(a.x.min(b.x) - r, a.y.min(b.y) - r));
        let (i1, j1) = self.cell_of(Point2::new(a.x.max(b.x) + r, a.y.max(b.y) + r));
        (j0..=j1).flat_map(move |j| (i0..=i1).flat_map(move |k| self.cells[j * self.nx + k].iter().map(move |&s| self.segs[s as usize])))
    }
}

/// The exact distance between the segments `a`-`b` and `c`-`d`.
pub(super) fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let cross = |o: Point2, p: Point2, q: Point2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2, d3, d4) = (cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return 0.0;
    }
    seg_dist(a, c, d).min(seg_dist(b, c, d)).min(seg_dist(c, a, b)).min(seg_dist(d, a, b))
}
