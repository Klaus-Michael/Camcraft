//! The layout and the construction reading of the zigzag rows (#4895 step c2, design `docs/design/path-kernel-k0-rev3.md` 5.2 "Rings and rows"): parallel lines across the tool-centre area clipped to it (Held, On the Computational Geometry of Pocket Machining, 1991; the clip of a line by a polygon of `Region::clip_polyline`), and the distance of each point of a row to what is cut before it. A row is a line, so the distance to a neighbour row is the spacing across and the gap along (our own design notes).

use crate::Point2;

/// The frame of the rows: the middle of the area, the row direction `u` and
/// its normal `n` (rows are the lines of constant `v` along `u`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    mid: Point2,
    u: (f64, f64),
    n: (f64, f64),
}

impl Frame {
    pub(super) fn new(mid: Point2, angle_deg: f64) -> Self {
        let (s, c) = angle_deg.to_radians().sin_cos();
        Self { mid, u: (c, s), n: (-s, c) }
    }
    /// The position along the rows of `q`.
    pub(super) fn t(&self, q: Point2) -> f64 {
        (q.x - self.mid.x) * self.u.0 + (q.y - self.mid.y) * self.u.1
    }
    /// The position across the rows of `q`.
    pub(super) fn v(&self, q: Point2) -> f64 {
        (q.x - self.mid.x) * self.n.0 + (q.y - self.mid.y) * self.n.1
    }
    /// The point at `v` across and `t` along.
    pub(super) fn at(&self, v: f64, t: f64) -> Point2 {
        Point2::new(self.mid.x + v * self.n.0 + t * self.u.0, self.mid.y + v * self.n.1 + t * self.u.1)
    }
}

/// The rows: the first `v`, the spacing, and for each row its pieces as
/// intervals `(lo, hi)` of `t`, sorted and apart.
pub(super) struct Layout {
    pub frame: Frame,
    pub vmin: f64,
    pub spacing: f64,
    pub rows: Vec<Vec<(f64, f64)>>,
}

impl Layout {
    /// The position across of row `i`.
    pub(super) fn v(&self, i: usize) -> f64 {
        self.vmin + i as f64 * self.spacing
    }

    /// The row nearest to `v` that has a piece, or none.
    pub(super) fn nearest(&self, v: f64) -> Option<usize> {
        let last = self.rows.len().checked_sub(1)?;
        let at = if self.spacing > 0.0 { (((v - self.vmin) / self.spacing).round().max(0.0) as usize).min(last) } else { 0 };
        (0..=last).find_map(|d| [at.checked_add(d).filter(|j| *j <= last), at.checked_sub(d)].into_iter().flatten().find(|j| !self.rows[*j].is_empty()))
    }

    /// The most rows beside a row that can lie within `cap` of it.
    fn reach(&self, cap: f64) -> usize {
        if self.spacing > 0.0 { ((cap / self.spacing).ceil().max(1.0) as usize).min(self.rows.len()) } else { 0 }
    }

    /// The reading of the piece `(lo, hi)` of row `i`: the distance of each
    /// point, read every `h` or less, to what is cut before it. That is the
    /// opening (outside its circle, centre `c`, radius `r`; inside reads 0) or
    /// a piece of a row of a lower rank in `rank` within `cap` across.
    pub(super) fn read(&self, i: usize, (lo, hi): (f64, f64), h: f64, cap: f64, rank: &[usize], (c, r): (Point2, f64)) -> Reading {
        let mut out = Reading { min: f64::INFINITY, max: 0.0, max_at: self.frame.at(self.v(i), lo) };
        let reach = self.reach(cap);
        let near: Vec<(usize, f64)> = (i.saturating_sub(reach)..=i.saturating_add(reach).min(self.rows.len().saturating_sub(1)))
            .filter(|j| *j != i && rank[*j] < rank[i] && !self.rows[*j].is_empty())
            .map(|j| (j, (j as f64 - i as f64).abs() * self.spacing))
            .collect();
        let n = ((hi - lo) / h).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = lo + (hi - lo) * k as f64 / n as f64;
            let q = self.frame.at(self.v(i), t);
            let mut d = ((q.x - c.x).hypot(q.y - c.y) - r).max(0.0);
            for (j, across) in &near {
                d = d.min(across.hypot(gap(&self.rows[*j], t)));
            }
            out.min = out.min.min(d);
            if d > out.max {
                (out.max, out.max_at) = (d, q);
            }
        }
        out
    }
}

/// The distance along the rows from `t` to the nearest of `pieces` (sorted, apart).
fn gap(pieces: &[(f64, f64)], t: f64) -> f64 {
    let at = pieces.partition_point(|p| p.0 <= t);
    let before = at.checked_sub(1).and_then(|k| pieces.get(k)).map_or(f64::INFINITY, |p| (t - p.1).max(0.0));
    let after = pieces.get(at).map_or(f64::INFINITY, |p| p.0 - t);
    before.min(after)
}

/// What a piece reads: the least and the largest reading over its points
/// and the point of the largest.
pub(super) struct Reading {
    pub min: f64,
    pub max: f64,
    pub max_at: Point2,
}
