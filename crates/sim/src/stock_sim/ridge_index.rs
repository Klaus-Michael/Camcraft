//! The ridge rest pass's segment index (#7666): a uniform XY bucket grid
//! over the centre path's segment boxes, so a lattice column reads only
//! the segments whose box test it can pass, in stream order, where it
//! read every segment before.
//!
//! Provenance: uniform grid binning (Ericson, "Real-Time Collision
//! Detection" 7.1); our own design notes. Nothing from vendor material.
//!
//! ## The law here
//!
//! - **A superset, in stream order.** Each segment is listed once in
//!   each bucket that its box, grown by `pad`, touches, and the lists
//!   are in ascending segment index. `pad` is at least every grow that a
//!   reader's box test uses (`walk`'s band, `flank`'s reach).
//! - **Why no accepted segment is lost.** A point `q` that passes a box
//!   test grown by `g <= pad` has `x0 - pad <= x0 - g <= q.x <= x1 + g
//!   <= x1 + pad` as computed: rounding to nearest is monotone, so the
//!   computed bounds keep the order of the exact ones. The bucket of a
//!   coordinate, `floor((v - o) / size)` clamped to the grid, never
//!   decreases as `v` grows, and the same function lists and reads. So
//!   the bucket of `q` lies in the segment's bucket range, in X and in Y.
//! - **The same answer, bit for bit.** The readers keep their own box
//!   tests. A listed segment that the test rejects was rejected before
//!   too. So each reader accepts the same segments in the same order and
//!   computes the same values.
//! - **Every segment where the law could not hold.** A grow that is not
//!   finite, a box that is not finite (a NaN bound passes every box
//!   test), a query point that is not finite, or more segments than a
//!   `u32` numbers: the reader gets every segment, in order, as before.
//! - **Bounded room.** A long segment is listed in each bucket that it
//!   spans. When that passes `SLOTS_PER_SEG` slots for each segment (plus
//!   `SLOTS_FLOOR`), the buckets are made 4 times larger, down to one
//!   bucket, which is the full loop again.
//! - **Work is counted.** `asked` is the number of points that readers
//!   asked about, `looked` the number of segments handed to them.

use crate::geometry::Point3;
use std::cell::Cell;

/// A segment's XY box: `(x0, x1, y0, y1)`.
type Box2 = (f64, f64, f64, f64);

/// The most buckets along one axis of the grid.
const MAX_AXIS: usize = 512;
/// The slots the grid may keep for each segment before it coarsens.
const SLOTS_PER_SEG: u64 = 32;
/// The slots the grid may keep whatever the segment count.
const SLOTS_FLOOR: u64 = 1 << 20;

/// The segments a reader is handed for one point, in ascending index.
pub(super) enum Near<'a> {
    /// Every segment (the full loop).
    All(std::ops::Range<usize>),
    /// The segments listed in the point's bucket.
    Listed(std::slice::Iter<'a, u32>),
}

impl Iterator for Near<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        match self {
            Near::All(r) => r.next(),
            Near::Listed(it) => it.next().map(|&i| i as usize),
        }
    }
}

impl Near<'_> {
    fn remaining(&self) -> usize {
        match self {
            Near::All(r) => r.len(),
            Near::Listed(it) => it.len(),
        }
    }
}

/// The uniform bucket grid; `start[k]..start[k + 1]` of `items` is bucket
/// `k` (`k = ix + iy * nx`).
struct Grid {
    ox: f64,
    oy: f64,
    size: f64,
    nx: usize,
    ny: usize,
    start: Vec<usize>,
    items: Vec<u32>,
}

/// The bucket of `v` on an axis that starts at `o`: monotone in `v`.
fn bucket(v: f64, o: f64, size: f64, n: usize) -> usize {
    let (t, last) = (((v - o) / size).floor(), n.saturating_sub(1));
    if t >= last as f64 {
        last
    } else if t > 0.0 {
        t as usize
    } else {
        0 // at or below the first border, or NaN
    }
}

impl Grid {
    /// The bucket ranges of each grown box on a grid of `size`.
    fn ranges(grown: &[Box2], ox: f64, oy: f64, size: f64, nx: usize, ny: usize) -> impl Iterator<Item = [usize; 4]> + '_ {
        grown.iter().map(move |&(x0, x1, y0, y1)| {
            [bucket(x0, ox, size, nx), bucket(x1, ox, size, nx), bucket(y0, oy, size, ny), bucket(y1, oy, size, ny)]
        })
    }

    /// The grid over `grown`, or None when it cannot be laid out.
    fn new(grown: &[Box2], mut size: f64) -> Option<Grid> {
        let (mut ox, mut oy, mut ex, mut ey) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &(x0, x1, y0, y1) in grown {
            (ox, ex, oy, ey) = (ox.min(x0), ex.max(x1), oy.min(y0), ey.max(y1));
        }
        let cap = SLOTS_PER_SEG.saturating_mul(grown.len() as u64).saturating_add(SLOTS_FLOOR);
        loop {
            if !(size.is_finite() && size > 0.0) {
                return None;
            }
            let axis = |span: f64| (((span / size).floor().min(MAX_AXIS as f64)) as usize).saturating_add(1);
            let (nx, ny) = (axis(ex - ox), axis(ey - oy));
            let slots = Self::ranges(grown, ox, oy, size, nx, ny).fold(0u64, |s, [a, b, c, d]| {
                let w = (b.saturating_sub(a) as u64 + 1).saturating_mul(d.saturating_sub(c) as u64 + 1);
                s.saturating_add(w)
            });
            if slots > cap && (nx > 1 || ny > 1) {
                size *= 4.0;
                continue;
            }
            let mut start = vec![0usize; nx * ny + 1];
            for [a, b, c, d] in Self::ranges(grown, ox, oy, size, nx, ny) {
                for iy in c..=d {
                    for ix in a..=b {
                        *start.get_mut(ix + iy * nx + 1)? += 1;
                    }
                }
            }
            let mut sum = 0usize;
            for s in start.iter_mut() {
                sum += *s;
                *s = sum;
            }
            let mut fill = start.clone();
            let mut items = vec![0u32; *start.last()?];
            for (i, [a, b, c, d]) in Self::ranges(grown, ox, oy, size, nx, ny).enumerate() {
                for iy in c..=d {
                    for ix in a..=b {
                        let at = fill.get_mut(ix + iy * nx)?;
                        *items.get_mut(*at)? = u32::try_from(i).ok()?;
                        *at += 1;
                    }
                }
            }
            return Some(Grid { ox, oy, size, nx, ny, start, items });
        }
    }

    /// The list of the bucket that holds `(x, y)`.
    fn listed(&self, x: f64, y: f64) -> Option<&[u32]> {
        let k = bucket(x, self.ox, self.size, self.nx) + bucket(y, self.oy, self.size, self.ny) * self.nx;
        self.items.get(*self.start.get(k)?..*self.start.get(k + 1)?)
    }
}

/// The centre path's segments by XY bucket (None: the full loop), with
/// the work it did.
pub(super) struct SegIndex {
    n: usize,
    grid: Option<Grid>,
    asked: Cell<u64>,
    looked: Cell<u64>,
}

impl SegIndex {
    /// The full loop: every segment for every point.
    pub(super) fn all(n: usize) -> SegIndex {
        SegIndex { n, grid: None, asked: Cell::new(0), looked: Cell::new(0) }
    }

    /// The index for readers whose box tests grow each box by one of
    /// `grows`; buckets about as wide as the largest grow.
    pub(super) fn new(boxes: &[Box2], grows: &[f64]) -> SegIndex {
        Self::with_size(boxes, grows, grows.iter().fold(0.0f64, |p, &g| p.max(g)))
    }

    /// `new` with buckets of side `size` (coarsened when long segments
    /// would fill too many slots).
    pub(super) fn with_size(boxes: &[Box2], grows: &[f64], size: f64) -> SegIndex {
        let n = boxes.len();
        if grows.iter().any(|g| !g.is_finite()) || u32::try_from(n).is_err() {
            return Self::all(n);
        }
        let pad = grows.iter().fold(0.0f64, |p, &g| p.max(g));
        let grown: Vec<Box2> = boxes.iter().map(|&(x0, x1, y0, y1)| (x0 - pad, x1 + pad, y0 - pad, y1 + pad)).collect();
        if grown.iter().any(|&(x0, x1, y0, y1)| !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite())) {
            return Self::all(n);
        }
        let size = {
            let (mut ox, mut oy, mut ex, mut ey) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            for &(x0, x1, y0, y1) in &grown {
                (ox, ex, oy, ey) = (ox.min(x0), ex.max(x1), oy.min(y0), ey.max(y1));
            }
            size.max((ex - ox) / MAX_AXIS as f64).max((ey - oy) / MAX_AXIS as f64)
        };
        SegIndex { n, grid: Grid::new(&grown, size), asked: Cell::new(0), looked: Cell::new(0) }
    }

    /// The segments whose box test `q` may pass, in ascending index.
    pub(super) fn near(&self, q: Point3) -> Near<'_> {
        let listed = match &self.grid {
            Some(g) if q.x.is_finite() && q.y.is_finite() => g.listed(q.x, q.y),
            _ => None,
        };
        let near = listed.map_or(Near::All(0..self.n), |l| Near::Listed(l.iter()));
        self.asked.set(self.asked.get().saturating_add(1));
        self.looked.set(self.looked.get().saturating_add(near.remaining() as u64));
        near
    }

    /// The points asked about so far.
    pub(super) fn asked(&self) -> u64 {
        self.asked.get()
    }

    /// The segments handed out so far.
    pub(super) fn looked(&self) -> u64 {
        self.looked.get()
    }

    /// Whether the index lists by bucket (false: the full loop).
    #[cfg(test)]
    pub(super) fn bucketed(&self) -> bool {
        self.grid.is_some()
    }
}
