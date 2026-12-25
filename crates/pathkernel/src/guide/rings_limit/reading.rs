//! The construction reading of the offset rings (#4895 step c1, design `docs/design/path-kernel-k0-rev3.md` 5.2 "Rings and rows"): the distance of each point of a ring to what is cut before it, read on points one `h` apart and a grid of the segments of the deeper rings (the distance to a polyline; a uniform grid of cells as the usual bounded-neighbour search of computational geometry; our own design notes).

use crate::{Point2, seg_dist};
use std::collections::HashMap;

/// The segments of some closed loops in a uniform grid of square cells.
pub(super) struct Grid {
    cell: f64,
    segs: Vec<(Point2, Point2)>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

/// The cell of a coordinate. Coordinates are finite and bounded by the
/// region checks; the cast saturates.
fn at(v: f64, cell: f64) -> i64 {
    (v / cell).floor() as i64
}

impl Grid {
    /// The grid of the closed `loops` with square cells of side `cell`, or
    /// none when a segment would need more than `max` cell entries in all
    /// (the work bound).
    pub(super) fn new(loops: &[&[Point2]], cell: f64, max: usize) -> Option<Self> {
        let mut g = Self { cell, segs: Vec::new(), cells: HashMap::new() };
        let mut used = 0usize;
        for pts in loops {
            for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                let (x0, x1) = (at(a.x.min(b.x), cell), at(a.x.max(b.x), cell));
                let (y0, y1) = (at(a.y.min(b.y), cell), at(a.y.max(b.y), cell));
                let n = usize::try_from(x1.saturating_sub(x0).saturating_add(1))
                    .ok()?
                    .checked_mul(usize::try_from(y1.saturating_sub(y0).saturating_add(1)).ok()?)?;
                used = used.checked_add(n).filter(|u| *u <= max)?;
                let id = g.segs.len();
                g.segs.push((*a, *b));
                for cx in x0..=x1 {
                    for cy in y0..=y1 {
                        g.cells.entry((cx, cy)).or_default().push(id);
                    }
                }
            }
        }
        Some(g)
    }

    /// The distance from `q` to the nearest segment, exact when it is at
    /// most one cell; infinite when no segment lies within one cell.
    pub(super) fn nearest(&self, q: Point2) -> f64 {
        let (cx, cy) = (at(q.x, self.cell), at(q.y, self.cell));
        let mut best = f64::INFINITY;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let key = (cx.saturating_add(dx), cy.saturating_add(dy));
                for &i in self.cells.get(&key).map_or(&[][..], Vec::as_slice) {
                    let (a, b) = self.segs[i];
                    best = best.min(seg_dist(q, a, b));
                }
            }
        }
        if best <= self.cell { best } else { f64::INFINITY }
    }
}

/// The points of the closed ring `pts`: each vertex, and the points between
/// two vertices at most `h` apart.
pub(super) fn samples(pts: &[Point2], h: f64) -> Vec<Point2> {
    let mut out = Vec::new();
    for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
        let n = ((b.x - a.x).hypot(b.y - a.y) / h).ceil().max(1.0) as usize;
        for i in 0..n {
            let t = i as f64 / n as f64;
            out.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    out
}

/// The number of points [`samples`] makes for a closed ring.
pub(super) fn sample_count(pts: &[Point2], h: f64) -> usize {
    pts.iter().zip(pts.iter().cycle().skip(1)).map(|(a, b)| ((b.x - a.x).hypot(b.y - a.y) / h).ceil().max(1.0) as usize).fold(0, usize::saturating_add)
}

/// What a ring reads: the least and the largest reading over its points
/// and the point of the largest.
pub(super) struct Reading {
    pub min: f64,
    pub max: f64,
    pub max_at: Point2,
}

/// The reading of each point of `ring`: the distance to the deeper rings in
/// `deeper`, or outside the opening circle (centre `c`, radius `r`: the
/// tool-centre circle of the helix), whichever is nearer. A point inside the
/// circle reads 0: the opening cleared it.
pub(super) fn read(ring: &[Point2], h: f64, deeper: Option<&Grid>, (c, r): (Point2, f64)) -> Reading {
    let mut out = Reading { min: f64::INFINITY, max: 0.0, max_at: ring.first().copied().unwrap_or(c) };
    for q in samples(ring, h) {
        let open = ((q.x - c.x).hypot(q.y - c.y) - r).max(0.0);
        let d = deeper.map_or(f64::INFINITY, |g| g.nearest(q)).min(open);
        out.min = out.min.min(d);
        if d > out.max {
            (out.max, out.max_at) = (d, q);
        }
    }
    out
}
