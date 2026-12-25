//! Exact signed distance between a swept tool band and a fixture (#7223):
//! positive = clearance (mm), negative = penetration depth (mm).
//!
//! Uses the same [`SweptBand`] convex support mapping, [`FixtureMesh`]
//! BVH, and GJK simplex machinery as the fixture collision check, so
//! clearance and collision verdicts read the exact same geometry.
//!
//! Provenance: GJK distance (Gilbert-Johnson-Keerthi 1988; van den
//! Bergen 1999) with branch-and-bound BVH traversal (Ericson 2005);
//! signed penetration depth via surface distance of deepest interior
//! support points. Our own code.

use crate::fixture::{FixtureBox, FIXTURE_HIT_TOL};
use crate::geometry::Point3;

use super::bvh::tri_box;
use super::gjk::{self, Boxed, Support, SweptBand, Tri, V};
use super::{swept_band, v, FixtureMesh};

/// Iteration cap for GJK distance (matches `gjk::MAX_ITERS`).
const MAX_ITERS: usize = 48;
/// Relative convergence tolerance for GJK distance.
const REL_EPS: f64 = 1e-12;
/// Absolute convergence tolerance (mm) — far tighter than 0.01 mm.
const ABS_EPS: f64 = 1e-9;
/// Cap on collected colliding triangles when estimating penetration depth.
const MAX_HIT_TRIS: usize = 256;

/// Exact Euclidean distance between two axis-aligned boxes (0.0 when overlapping).
#[must_use]
pub(super) fn box_dist(alo: V, ahi: V, blo: V, bhi: V) -> f64 {
    let mut sq = 0.0f64;
    for k in 0..3 {
        let d = if ahi[k] < blo[k] {
            blo[k] - ahi[k]
        } else if bhi[k] < alo[k] {
            alo[k] - bhi[k]
        } else {
            0.0
        };
        sq += d * d;
    }
    sq.sqrt()
}

/// Exact Euclidean distance between two convex shapes, pruned early once
/// the supporting-hyperplane lower bound exceeds `upper_bound`.
/// Returns `0.0` on contact, overlap, or non-finite input.
#[must_use]
pub(super) fn gjk_distance_bounded(a: &impl Support, b: &impl Support, upper_bound: f64) -> f64 {
    let cso = |d: V| gjk::sub(a.support(d), b.support(gjk::neg(d)));
    let mut v = cso([1.0, 0.0, 0.0]);
    let mut simplex: Vec<V> = Vec::with_capacity(4);
    let mut best_lb = 0.0f64;
    for _ in 0..MAX_ITERS {
        let vv = gjk::dot(v, v);
        if !vv.is_finite() || vv <= 1e-30 {
            return 0.0;
        }
        let d_ub = vv.sqrt();
        let w = cso(gjk::neg(v));
        let vw = gjk::dot(v, w);
        if !vw.is_finite() {
            return 0.0;
        }
        let lb = (vw / d_ub).max(0.0);
        if lb > best_lb {
            best_lb = lb;
        }
        if best_lb > upper_bound {
            return best_lb;
        }
        if vv - vw <= REL_EPS * vv || d_ub - lb <= ABS_EPS {
            return best_lb;
        }
        simplex.push(w);
        match gjk::closest(&mut simplex) {
            Some(nv) => v = nv,
            None => return 0.0,
        }
    }
    best_lb
}

/// Distance from a point `p` to a triangle `tri`.
#[must_use]
fn point_tri_dist(p: V, tri: &[V; 3]) -> f64 {
    let (closest, _) = gjk::on_triangle(
        gjk::sub(tri[0], p),
        gjk::sub(tri[1], p),
        gjk::sub(tri[2], p),
    );
    gjk::dot(closest, closest).sqrt()
}

/// Distance from a 2D point `(px, py)` to an axis-aligned rectangle.
fn pt_rect_xy(px: f64, py: f64, x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
    let dx = if px < x0 { x0 - px } else if px > x1 { px - x1 } else { 0.0 };
    let dy = if py < y0 { y0 - py } else if py > y1 { py - y1 } else { 0.0 };
    dx.hypot(dy)
}

/// Exact distance in XY from segment `a->b` to rectangle `[x0, x1] x [y0, y1]`.
fn seg_rect_xy(a: [f64; 2], b: [f64; 2], x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
    // Check endpoints first, then segment against each of the 4 rectangle edges.
    let mut best = pt_rect_xy(a[0], a[1], x0, x1, y0, y1).min(pt_rect_xy(b[0], b[1], x0, x1, y0, y1));
    if best == 0.0 {
        return 0.0;
    }
    let edges = [
        ([x0, y0], [x1, y0]),
        ([x1, y0], [x1, y1]),
        ([x1, y1], [x0, y1]),
        ([x0, y1], [x0, y0]),
    ];
    for (c, d) in edges {
        best = best.min(seg_seg_xy(a, b, c, d));
        if best == 0.0 {
            return 0.0;
        }
    }
    best
}

fn seg_seg_xy(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let r = [a[0] - c[0], a[1] - c[1]];
    let cross = u[0] * v[1] - u[1] * v[0];
    if cross.abs() > 1e-18 {
        let t = (v[0] * r[1] - v[1] * r[0]) / cross;
        let s = (u[0] * r[1] - u[1] * r[0]) / cross;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s) {
            return 0.0;
        }
    }
    pt_seg_xy(a, c, d)
        .min(pt_seg_xy(b, c, d))
        .min(pt_seg_xy(c, a, b))
        .min(pt_seg_xy(d, a, b))
}

fn pt_seg_xy(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let den = abx * abx + aby * aby;
    let t = if den > 0.0 { (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / den).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - (a[0] + t * abx)).hypot(p[1] - (a[1] + t * aby))
}

impl FixtureMesh {
    /// Exact unsigned Euclidean distance from point `p` to the nearest
    /// triangle of this closed mesh, via BVH branch-and-bound.
    #[must_use]
    pub fn surface_distance(&self, p: Point3) -> f64 {
        if !p.is_finite() || self.bvh.nodes.is_empty() {
            return 0.0;
        }
        let q = v(p);
        let mut best = f64::INFINITY;
        let mut stack: Vec<(usize, f64)> = Vec::with_capacity(64);
        stack.push((0, box_dist(q, q, self.bvh.nodes[0].lo, self.bvh.nodes[0].hi)));
        while let Some((ni, lb)) = stack.pop() {
            if lb >= best {
                continue;
            }
            let Some(n) = self.bvh.nodes.get(ni) else { continue };
            if n.count > 0 {
                let (s, e) = (n.first as usize, n.first as usize + n.count as usize);
                for &ti in self.bvh.order.get(s..e).unwrap_or(&[]) {
                    if let Some(tri) = self.tris.get(ti as usize) {
                        let d = point_tri_dist(q, tri);
                        if d < best {
                            best = d;
                        }
                    }
                }
            } else {
                let l = n.first as usize;
                let r = l + 1;
                let dl = self.bvh.nodes.get(l).map_or(f64::INFINITY, |c| box_dist(q, q, c.lo, c.hi));
                let dr = self.bvh.nodes.get(r).map_or(f64::INFINITY, |c| box_dist(q, q, c.lo, c.hi));
                if dl <= dr {
                    if dr < best { stack.push((r, dr)); }
                    if dl < best { stack.push((l, dl)); }
                } else {
                    if dl < best { stack.push((l, dl)); }
                    if dr < best { stack.push((r, dr)); }
                }
            }
        }
        best
    }

    /// Exact signed distance (mm) from an upright swept tool band to this
    /// closed mesh: positive = clearance, negative = penetration depth.
    /// Returns `None` on non-finite input.
    #[must_use]
    pub fn band_signed_distance(&self, p0: Point3, p1: Point3, lo: f64, hi: f64, r: f64, pad: f64) -> Option<f64> {
        self.band_signed_distance_along(p0, p1, gjk::UP, lo, hi, r, pad)
    }

    /// [`Self::band_signed_distance`] with the band standing along `axis`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn band_signed_distance_along(
        &self,
        p0: Point3,
        p1: Point3,
        axis: [f64; 3],
        lo: f64,
        hi: f64,
        r: f64,
        pad: f64,
    ) -> Option<f64> {
        let band = swept_band(p0, p1, axis, lo, hi, r)?;
        if !pad.is_finite() || self.bvh.nodes.is_empty() {
            return None;
        }
        let pad = pad.max(0.0);
        let hit_limit = pad + FIXTURE_HIT_TOL + self.pad;
        let (blo, bhi) = band.bounds();
        let mut best = f64::INFINITY;
        let mut hit_tris: Vec<usize> = Vec::new();
        let mut stack: Vec<(usize, f64)> = Vec::with_capacity(64);
        stack.push((0, box_dist(blo, bhi, self.bvh.nodes[0].lo, self.bvh.nodes[0].hi)));
        while let Some((ni, lb)) = stack.pop() {
            let prune = best.max(hit_limit);
            if lb > prune {
                continue;
            }
            let Some(n) = self.bvh.nodes.get(ni) else { continue };
            if n.count > 0 {
                let (s, e) = (n.first as usize, n.first as usize + n.count as usize);
                for &ti in self.bvh.order.get(s..e).unwrap_or(&[]) {
                    let Some(tri) = self.tris.get(ti as usize) else { continue };
                    let (tlo, thi) = tri_box(tri);
                    if box_dist(blo, bhi, tlo, thi) > best.max(hit_limit) {
                        continue;
                    }
                    let d = gjk_distance_bounded(&band, &Tri(*tri), best.max(hit_limit));
                    if d < best {
                        best = d;
                    }
                    if d <= hit_limit && hit_tris.len() < MAX_HIT_TRIS {
                        hit_tris.push(ti as usize);
                    }
                }
            } else {
                let l = n.first as usize;
                let r_idx = l + 1;
                let dl = self.bvh.nodes.get(l).map_or(f64::INFINITY, |c| box_dist(blo, bhi, c.lo, c.hi));
                let dr = self.bvh.nodes.get(r_idx).map_or(f64::INFINITY, |c| box_dist(blo, bhi, c.lo, c.hi));
                let prune = best.max(hit_limit);
                if dl <= dr {
                    if dr <= prune { stack.push((r_idx, dr)); }
                    if dl <= prune { stack.push((l, dl)); }
                } else {
                    if dl <= prune { stack.push((l, dl)); }
                    if dr <= prune { stack.push((r_idx, dr)); }
                }
            }
        }
        if best > hit_limit {
            let mid = 0.5 * (band.lo + band.hi);
            let probe = gjk::add(band.p0, gjk::scale(band.a, mid));
            let pt = Point3::new(probe[0], probe[1], probe[2]);
            if self.contains(pt) {
                return Some(-self.surface_distance(pt).max(FIXTURE_HIT_TOL));
            }
            return Some((best - pad).max(FIXTURE_HIT_TOL));
        }
        // Strict-dip Z law for upright bands: flush Z contact on the top/bottom
        // face of a closed fixture mesh is 0.0 clearance, not a collision.
        if band.a == gjk::UP {
            let root = &self.bvh.nodes[0];
            let z_lo = band.p0[2].min(band.p1[2]) + band.lo;
            let z_hi = band.p0[2].max(band.p1[2]) + band.hi;
            let z_ov = (root.hi[2] - z_lo).min(z_hi - root.lo[2]);
            if z_ov <= FIXTURE_HIT_TOL + self.pad {
                return Some(0.0);
            }
        }
        Some(-self.penetration_depth(&band, &hit_tris, best, hit_limit))
    }

    fn penetration_depth(&self, band: &SweptBand, hit_tris: &[usize], best: f64, hit_limit: f64) -> f64 {
        let mut depth = 0.0f64;
        let mut sample = |q: V| {
            let pt = Point3::new(q[0], q[1], q[2]);
            if self.contains(pt) {
                depth = depth.max(self.surface_distance(pt));
            }
        };
        let run = gjk::sub(band.p1, band.p0);
        let run_sq = gjk::dot(run, run);
        for &ti in hit_tris {
            let Some(&[a, b, c]) = self.tris.get(ti) else { continue };
            let n = gjk::cross(gjk::sub(b, a), gjk::sub(c, a));
            let nl = gjk::dot(n, n).sqrt();
            if !(nl.is_finite() && nl > 1e-12) {
                continue;
            }
            let unit_n = gjk::scale(n, 1.0 / nl);
            let neg_n = gjk::neg(unit_n);
            let da = gjk::dot(neg_n, band.a);
            let perp = gjk::sub(neg_n, gjk::scale(band.a, da));
            let pl = gjk::dot(perp, perp).sqrt();
            let radial = if pl > 1e-12 && pl.is_finite() { gjk::scale(perp, band.r / pl) } else { [0.0; 3] };
            let cent = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
            let t = if run_sq > 1e-24 { (gjk::dot(gjk::sub(cent, band.p0), run) / run_sq).clamp(0.0, 1.0) } else { 0.0 };
            let seg_pt = gjk::add(band.p0, gjk::scale(run, t));
            let h_proj = gjk::dot(gjk::sub(cent, seg_pt), band.a).clamp(band.lo, band.hi);
            for base in [band.p0, band.p1, seg_pt] {
                for h in [band.lo, h_proj, band.hi] {
                    let axis_pt = gjk::add(base, gjk::scale(band.a, h));
                    sample(axis_pt);
                    sample(gjk::add(axis_pt, gjk::scale(radial, 0.5)));
                    sample(gjk::add(axis_pt, radial));
                }
            }
        }
        let mid_h = 0.5 * (band.lo + band.hi);
        sample(gjk::add(band.p0, gjk::scale(band.a, mid_h)));
        sample(gjk::add(band.p1, gjk::scale(band.a, mid_h)));
        if depth > 0.0 {
            depth
        } else {
            (hit_limit - best).max(FIXTURE_HIT_TOL)
        }
    }
}

/// Exact signed distance (mm) from a swept tool band to an axis-aligned
/// [`FixtureBox`]: positive = clearance, negative = penetration depth,
/// `0.0` on flush Z contact (matching the strict-dip Z law).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn band_signed_distance_box(
    p0: Point3,
    p1: Point3,
    axis: [f64; 3],
    lo: f64,
    hi: f64,
    r: f64,
    b: &FixtureBox,
    pad: f64,
) -> Option<f64> {
    let band = swept_band(p0, p1, axis, lo, hi, r)?;
    if !(pad.is_finite() && b.min.is_finite() && b.max.is_finite()) {
        return None;
    }
    let pad = pad.max(0.0);
    let (m, x) = (v(b.min), v(b.max));
    let boxed = Boxed { lo: [0, 1, 2].map(|k| m[k].min(x[k])), hi: [0, 1, 2].map(|k| m[k].max(x[k])) };
    let d = gjk_distance_bounded(&band, &boxed, f64::INFINITY);
    if d > pad + FIXTURE_HIT_TOL {
        return Some((d - pad).max(FIXTURE_HIT_TOL));
    }
    if band.a == gjk::UP {
        let z_lo = band.p0[2].min(band.p1[2]) + band.lo;
        let z_hi = band.p0[2].max(band.p1[2]) + band.hi;
        let z_ov = (boxed.hi[2] - z_lo).min(z_hi - boxed.lo[2]);
        if z_ov <= FIXTURE_HIT_TOL {
            return Some(0.0);
        }
        let xy_d = seg_rect_xy(
            [band.p0[0], band.p0[1]],
            [band.p1[0], band.p1[1]],
            boxed.lo[0],
            boxed.hi[0],
            boxed.lo[1],
            boxed.hi[1],
        );
        let xy_ov = band.r + pad - xy_d;
        if xy_ov <= 0.0 {
            return Some(-(pad - d).max(FIXTURE_HIT_TOL));
        }
        return Some(-xy_ov.min(z_ov).max(FIXTURE_HIT_TOL));
    }
    let (blo, bhi) = band.bounds();
    let pen = (0..3)
        .map(|k| (boxed.hi[k] - blo[k]).min(bhi[k] - boxed.lo[k]))
        .fold(f64::INFINITY, f64::min);
    Some(-pen.max(FIXTURE_HIT_TOL))
}
