//! Issue #7492: an XY bucket grid over the solids' facets (a uniform-grid
//! broad phase, as [`super::solid_index`]) for law (c4)'s stock-top
//! re-read, which asks [`super::traverse_solids::top_under`] about one
//! column at a time; each ask clipped every facet of the stock and the
//! part. Our own design; no vendor source.
//!
//! The grid gives the same top, bit for bit. An ask is a square about a
//! point (a trace of no length), so its four half-planes read `x - a.x`
//! and `y - a.y` alone. A facet whose plan box lies more than [`MARGIN`]
//! outside the square on one side has every vertex outside that
//! half-plane, and so has every point the other cuts make on it (each
//! within rounding of an edge, far under the margin for coordinates
//! within [`FAR`]). Its clip is empty and raises no height. Every other
//! facet is read by the same clip ([`top_over`]), in its own place in the
//! solids' order, so the heights are raised in the same sequence. A
//! facet with a coordinate that is not finite or lies beyond [`FAR`]
//! rides a list read by every ask. An ask that is not finite, or lies
//! beyond [`FAR`], is answered from every facet.

use super::traverse_solids::{top_over, top_under};
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// How far outside the square a facet's plan box must lie to be skipped.
const MARGIN: f64 = 1e-6;
/// A coordinate (or an ask's radius) past this is read the slow way.
const FAR: f64 = 1e6;
/// A facet whose plan box spans more cells than this is read by every ask.
const BIG_CELLS: usize = 1024;
/// The most cells along one side.
const MAX_SIDE: usize = 2048;

pub(super) struct FacetGrid<'a> {
    solids: &'a [&'a [Triangle]],
    /// The index of each solid's first facet in the solids' order.
    starts: Vec<usize>,
    lo: [f64; 2],
    cell: f64,
    /// Cells along x and y; 0 when there is no grid (every ask reads every facet).
    nx: usize,
    ny: usize,
    /// Cell `c`'s facets are `entries[offsets[c]..offsets[c + 1]]`.
    offsets: Vec<usize>,
    entries: Vec<u32>,
    always: Vec<u32>,
}

/// A facet's plan box `[x0, x1, y0, y1]`, or `None` when a coordinate is
/// not finite or lies beyond [`FAR`].
fn plan_box(t: &Triangle) -> Option<[f64; 4]> {
    let near = |v: f64| v.is_finite() && v.abs() <= FAR;
    if ![t.a, t.b, t.c].iter().all(|p| near(p.x) && near(p.y) && near(p.z)) {
        return None;
    }
    Some([t.a.x.min(t.b.x).min(t.c.x), t.a.x.max(t.b.x).max(t.c.x), t.a.y.min(t.b.y).min(t.c.y), t.a.y.max(t.b.y).max(t.c.y)])
}

impl<'a> FacetGrid<'a> {
    pub(super) fn new(solids: &'a [&'a [Triangle]]) -> Self {
        let mut starts = Vec::with_capacity(solids.len());
        let mut n = 0usize;
        for s in solids {
            starts.push(n);
            n += s.len();
        }
        let mut g = Self { solids, starts, lo: [0.0; 2], cell: 1.0, nx: 0, ny: 0, offsets: Vec::new(), entries: Vec::new(), always: Vec::new() };
        let flat = || solids.iter().flat_map(|s| s.iter()).map(plan_box);
        let (mut lo, mut hi, mut near) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2], 0usize);
        for b in flat().flatten() {
            (lo[0], hi[0], lo[1], hi[1]) = (lo[0].min(b[0]), hi[0].max(b[1]), lo[1].min(b[2]), hi[1].max(b[3]));
            near += 1;
        }
        if near == 0 || u32::try_from(n).is_err() {
            return g;
        }
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        // About one facet a cell, a 2048-cell side at most.
        let cell = (2.0 * (w * h / near as f64).sqrt()).max(w.max(h) / MAX_SIDE as f64).max(1e-3);
        (g.lo, g.cell) = (lo, cell);
        g.nx = ((w / cell).floor() as usize + 1).min(MAX_SIDE + 1);
        g.ny = ((h / cell).floor() as usize + 1).min(MAX_SIDE + 1);
        // Two passes: count each cell's facets, then place them.
        let mut counts = vec![0usize; g.nx * g.ny + 1];
        for b in flat() {
            if let Some((i0, i1, j0, j1)) = b.map(|b| g.span(b)).filter(|&(i0, i1, j0, j1)| (i1 - i0 + 1) * (j1 - j0 + 1) <= BIG_CELLS) {
                (j0..=j1).for_each(|j| (i0..=i1).for_each(|i| counts[j * g.nx + i + 1] += 1));
            }
        }
        for c in 1..counts.len() {
            counts[c] += counts[c - 1];
        }
        g.entries = vec![0; counts[g.nx * g.ny]];
        let mut fill = counts.clone();
        for (k, b) in flat().enumerate() {
            // `n` fits in u32 (checked above).
            let k = k as u32;
            match b.map(|b| g.span(b)).filter(|&(i0, i1, j0, j1)| (i1 - i0 + 1) * (j1 - j0 + 1) <= BIG_CELLS) {
                Some((i0, i1, j0, j1)) => {
                    for c in (j0..=j1).flat_map(|j| (i0..=i1).map(move |i| j * g.nx + i)) {
                        g.entries[fill[c]] = k;
                        fill[c] += 1;
                    }
                }
                None => g.always.push(k),
            }
        }
        g.offsets = counts;
        g
    }

    /// The cells `[x0, x1] x [y0, y1]` meets, clamped to the grid.
    fn span(&self, [x0, x1, y0, y1]: [f64; 4]) -> (usize, usize, usize, usize) {
        let c = |v: f64, o: f64, n: usize| {
            let f = ((v - o) / self.cell).floor();
            if f.is_nan() || f < 0.0 { 0 } else { (f as usize).min(n - 1) }
        };
        (c(x0, self.lo[0], self.nx), c(x1, self.lo[0], self.nx), c(y0, self.lo[1], self.ny), c(y1, self.lo[1], self.ny))
    }

    fn facet(&self, k: u32) -> Option<&'a Triangle> {
        let k = k as usize;
        let s = self.starts.partition_point(|&st| st <= k).checked_sub(1)?;
        self.solids.get(s)?.get(k - self.starts.get(s)?)
    }

    /// The facets an ask about `a` at half-side `r` reads, in the solids'
    /// order; `None` when it reads every facet.
    pub(super) fn candidates(&self, a: Point2, r: f64) -> Option<Vec<u32>> {
        let near = |v: f64| v.is_finite() && v.abs() <= FAR;
        if self.nx == 0 || !(near(a.x) && near(a.y) && (0.0..=FAR).contains(&r)) {
            return None;
        }
        let q = [a.x - r - MARGIN, a.x + r + MARGIN, a.y - r - MARGIN, a.y + r + MARGIN];
        let (i0, i1, j0, j1) = self.span(q);
        let mut out = self.always.clone();
        for j in j0..=j1 {
            let row = j * self.nx;
            let (Some(&s), Some(&e)) = (self.offsets.get(row + i0), self.offsets.get(row + i1 + 1)) else { continue };
            for &k in self.entries.get(s..e).unwrap_or_default() {
                let meets = self.facet(k).and_then(plan_box).is_some_and(|b| b[0] <= q[1] && q[0] <= b[1] && b[2] <= q[3] && q[2] <= b[3]);
                if meets {
                    out.push(k);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        Some(out)
    }

    /// [`top_under`] of the solids over the square of half-side `r` about
    /// `a`, the same value bit for bit (module doc).
    pub(super) fn top_under(&self, a: Point2, r: f64) -> Option<f64> {
        match self.candidates(a, r) {
            Some(c) => top_over(c.into_iter().filter_map(|k| self.facet(k)), a, a, r),
            None => top_under(self.solids, a, a, r),
        }
    }

    /// The grid's own memory, in bytes (the tests bound it).
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.starts.len() * std::mem::size_of::<usize>() + self.offsets.len() * std::mem::size_of::<usize>() + (self.entries.len() + self.always.len()) * std::mem::size_of::<u32>()
    }
}

#[cfg(test)]
#[path = "facet_grid_tests.rs"]
mod tests;
