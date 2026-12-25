//! Target-surface XY scoping for milling hidden-rest (`scan_hidden`).
//!
//! Provenance: standard 2D Liang-Barsky segment-vs-AABB rasterization,
//! polygon-rectangle clipping (`geo2d::Region::intersect`), and scanline
//! interior-point selection; nothing from vendor binaries.
//!
//! Cells strictly inside `scope` keep the fast center+witness path. Cells
//! strictly outside `scope` are skipped. Boundary cells (including cells
//! enclosing a narrow picked face that misses every scan column center, and
//! cells straddling edges or holes) are intersected with `scope` so every
//! overlapping stock witness inside `scope` is judged and out-of-scope stock
//! witnesses are ignored. An empty or unreadable scope fails closed.

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;

/// Area floor below which a scope or cell intersection is empty (mm^2).
const SCOPE_AREA_EPS: f64 = 1e-12;

/// Indexed view of the target XY surface scope for one `hidden_rest` scan.
pub(super) struct ScopeGrid<'a> {
    scope: &'a Region,
    bounds: (f64, f64, f64, f64),
    edges: Vec<(Point2, Point2)>,
}

/// Scoped evaluation context for one boundary cell `[xa, xb] x [ya, yb]`.
pub(super) struct BoundaryScope<'a> {
    pub(super) scope: &'a Region,
    pub(super) sub: &'a Region,
    pub(super) sub_bounds: (f64, f64, f64, f64),
    pub(super) center_in: bool,
    pub(super) witnesses: &'a [(f64, f64)],
}

impl<'a> ScopeGrid<'a> {
    /// Returns `None` (fail closed -> `OverBudget`) when `scope` is empty or
    /// its area/bounds are non-finite.
    pub(super) fn new(scope: &'a Region) -> Option<Self> {
        let area = scope.area();
        if scope.is_empty() || !area.is_finite() || area.abs() <= SCOPE_AREA_EPS {
            return None;
        }
        let (lo, hi) = scope.bounds()?;
        if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite()) {
            return None;
        }
        let mut edges = Vec::new();
        for lp in scope.loops() {
            let pts = lp.points();
            if pts.len() < 2 {
                continue;
            }
            for i in 0..pts.len() {
                edges.push((pts[i], pts[(i + 1) % pts.len()]));
            }
        }
        (!edges.is_empty()).then_some(Self {
            scope,
            bounds: (lo.x, lo.y, hi.x, hi.y),
            edges,
        })
    }

    pub(super) fn scope(&self) -> &'a Region {
        self.scope
    }

    pub(super) fn overlaps_bbox(&self, xa: f64, ya: f64, xb: f64, yb: f64) -> bool {
        let (bx0, by0, bx1, by1) = self.bounds;
        xb >= bx0 && xa <= bx1 && yb >= by0 && ya <= by1
    }

    /// Marks every cell in rows `ja..jb` intersected by any boundary edge of
    /// `scope` (outer loops and holes alike).
    pub(super) fn boundary_mask(
        &self,
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        (ja, jb): (usize, usize),
    ) -> Vec<bool> {
        let rows = jb.saturating_sub(ja);
        let mut mask = vec![false; nx.saturating_mul(rows)];
        if rows == 0 || nx == 0 {
            return mask;
        }
        let band_y0 = y0 + ja as f64 * cell;
        let band_y1 = y0 + jb as f64 * cell;
        for &(p, q) in &self.edges {
            let (ey0, ey1) = (p.y.min(q.y), p.y.max(q.y));
            if ey1 < band_y0 || ey0 > band_y1 {
                continue;
            }
            let (ex0, ex1) = (p.x.min(q.x), p.x.max(q.x));
            let i0 = (((ex0 - x0) / cell).floor().max(0.0) as usize).min(nx.saturating_sub(1));
            let i1 = (((ex1 - x0) / cell).floor().clamp(0.0, (nx - 1) as f64)) as usize;
            let j0 = (((ey0 - y0) / cell).floor().max(ja as f64) as usize).min(jb - 1);
            let j1 = (((ey1 - y0) / cell).floor().clamp(ja as f64, (jb - 1) as f64)) as usize;
            for iy in j0..=j1 {
                let ya = y0 + iy as f64 * cell;
                let yb = ya + cell;
                for ix in i0..=i1 {
                    let xa = x0 + ix as f64 * cell;
                    let xb = xa + cell;
                    if seg_hits_box(p, q, xa, ya, xb, yb) {
                        mask[ix + (iy - ja) * nx] = true;
                    }
                }
            }
        }
        mask
    }
}

/// Outcome of scoping one scan cell `[xa, xa + cell] x [ya, ya + cell]`.
pub(super) enum CellScope {
    Outside,
    Inside,
    Boundary { center_in: bool, sub: Region, bounds: (f64, f64, f64, f64), witnesses: Vec<(f64, f64)> },
}

struct SubScope {
    sub: Region,
    bounds: (f64, f64, f64, f64),
    witnesses: Vec<(f64, f64)>,
}

impl<'a> ScopeGrid<'a> {
    /// Classifies one cell `(ix, iy)` using its precomputed boundary flag.
    pub(super) fn classify_cell(
        &self,
        (x0, y0, cell): (f64, f64, f64),
        (ix, iy): (usize, usize),
        (cx, cy): (f64, f64),
        is_boundary: bool,
    ) -> CellScope {
        let (xa, ya) = (x0 + ix as f64 * cell, y0 + iy as f64 * cell);
        let (xb, yb) = (xa + cell, ya + cell);
        if !self.overlaps_bbox(xa, ya, xb, yb) {
            return CellScope::Outside;
        }
        let center_in = self.scope.contains(Point2::new(cx, cy));
        if !is_boundary {
            return if center_in { CellScope::Inside } else { CellScope::Outside };
        }
        match cell_sub_scope(self.scope, xa, ya, xb, yb) {
            Some(SubScope { sub, bounds, witnesses }) => CellScope::Boundary { center_in, sub, bounds, witnesses },
            None => CellScope::Outside,
        }
    }
}

/// Exact intersection `scope ∩ [xa, xb] x [ya, yb]` plus strictly interior witness
/// points, or `None` when the intersection has zero area.
fn cell_sub_scope(scope: &Region, xa: f64, ya: f64, xb: f64, yb: f64) -> Option<SubScope> {
    let rect_loop = Loop::new(vec![
        Point2::new(xa, ya),
        Point2::new(xb, ya),
        Point2::new(xb, yb),
        Point2::new(xa, yb),
    ])
    .ok()?;
    let rect = Region::new(vec![rect_loop]).ok()?;
    let sub = scope.intersect(&rect).ok()?;
    let area = sub.area();
    if sub.is_empty() || !area.is_finite() || area.abs() <= SCOPE_AREA_EPS {
        return None;
    }
    let (lo, hi) = sub.bounds()?;
    let witnesses = interior_points(&sub);
    if witnesses.is_empty() {
        return None;
    }
    Some(SubScope { sub, bounds: (lo.x, lo.y, hi.x, hi.y), witnesses })
}

/// Interior witness `(wx, wy)` strictly inside `triangle_xy(t) ∩ sub`, or `None`
/// if the triangle is vertical in XY or does not overlap `sub` with positive area.
pub(super) fn tri_scope_witness(
    t: &Triangle,
    sub: &Region,
    (sx0, sy0, sx1, sy1): (f64, f64, f64, f64),
) -> Option<(f64, f64)> {
    let tx0 = t.a.x.min(t.b.x).min(t.c.x);
    let tx1 = t.a.x.max(t.b.x).max(t.c.x);
    let ty0 = t.a.y.min(t.b.y).min(t.c.y);
    let ty1 = t.a.y.max(t.b.y).max(t.c.y);
    if tx1 < sx0 || tx0 > sx1 || ty1 < sy0 || ty0 > sy1 {
        return None;
    }
    let det = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
    let span = (tx1 - tx0).max(ty1 - ty0).max(1.0);
    if !det.is_finite() || det.abs() <= 1e-12 * span * span {
        return None;
    }
    let pts = if det > 0.0 {
        vec![Point2::new(t.a.x, t.a.y), Point2::new(t.b.x, t.b.y), Point2::new(t.c.x, t.c.y)]
    } else {
        vec![Point2::new(t.a.x, t.a.y), Point2::new(t.c.x, t.c.y), Point2::new(t.b.x, t.b.y)]
    };
    let tri_reg = Region::new(vec![Loop::new(pts).ok()?]).ok()?;
    let inter = tri_reg.intersect(sub).ok()?;
    let area = inter.area();
    if inter.is_empty() || !area.is_finite() || area.abs() <= SCOPE_AREA_EPS {
        return None;
    }
    interior_points(&inter).into_iter().next()
}

/// Strictly interior witness points of a non-empty `Region`, found by sweeping
/// horizontal scanlines halfway between consecutive distinct vertex Y levels.
pub(super) fn interior_points(reg: &Region) -> Vec<(f64, f64)> {
    let mut ys: Vec<f64> = reg
        .loops()
        .iter()
        .flat_map(|l| l.points().iter().map(|p| p.y))
        .filter(|y| y.is_finite())
        .collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() <= 1e-11);
    let mut out = Vec::new();
    let mut xs = Vec::new();
    for pair in ys.windows(2) {
        let ym = 0.5 * (pair[0] + pair[1]);
        xs.clear();
        for lp in reg.loops() {
            let pts = lp.points();
            let n = pts.len();
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                if (a.y <= ym && b.y > ym) || (b.y <= ym && a.y > ym) {
                    let t = (ym - a.y) / (b.y - a.y);
                    let x = a.x + t * (b.x - a.x);
                    if x.is_finite() {
                        xs.push(x);
                    }
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        for chunk in xs.as_chunks::<2>().0 {
            if chunk[1] - chunk[0] > 1e-11 {
                let xm = 0.5 * (chunk[0] + chunk[1]);
                if reg.contains(Point2::new(xm, ym)) {
                    out.push((xm, ym));
                }
            }
        }
    }
    out
}

/// Liang-Barsky segment vs closed AABB intersection test.
fn seg_hits_box(p: Point2, q: Point2, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (dir, dist) in [(-dx, p.x - x0), (dx, x1 - p.x), (-dy, p.y - y0), (dy, y1 - p.y)] {
        if dir.abs() <= 1e-15 {
            if dist < 0.0 {
                return false;
            }
        } else {
            let r = dist / dir;
            if dir < 0.0 {
                if r > t1 { return false; }
                t0 = t0.max(r);
            } else {
                if r < t0 { return false; }
                t1 = t1.min(r);
            }
        }
    }
    t0 <= t1
}
