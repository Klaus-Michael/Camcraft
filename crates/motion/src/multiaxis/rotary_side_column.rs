//! The side drop's column geometry (#7566), split out of
//! `rotary_side_drop` at the AGENTS 400-line seam: the column's top on
//! one facet (a disc slid along the drop, read on the facet clipped to
//! the column's span) and the ray read of the gap under the flank.
//!
//! Provenance: elementary geometry (polygon clipping by a plane, the
//! tangent of a disc to a segment) and the Moller-Trumbore ray-triangle
//! test (1997); our own design notes. No vendor material consulted.

use crate::geometry::{Point3, Triangle};

pub(super) fn add(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub(super) fn scale(a: Point3, k: f64) -> Point3 {
    Point3::new(a.x * k, a.y * k, a.z * k)
}

/// The column's top on one facet (module doc): the largest shift along
/// `m` at which the disc `|w| <= r` of the column, slid along `m`,
/// meets the facet clipped to the column's span `(p - base).u >= t0`,
/// with the facet point it meets.
pub(super) fn column_top(v: [Point3; 3], base: Point3, u: Point3, m: Point3, d: Point3, t0: f64, r: f64) -> Option<(f64, Point3)> {
    let h = v.map(|p| (p - base).dot(u) - t0);
    let mut poly: Vec<Point3> = Vec::with_capacity(4);
    for i in 0..3 {
        let j = (i + 1) % 3;
        if h[i] >= 0.0 {
            poly.push(v[i]);
        }
        if (h[i] >= 0.0) != (h[j] >= 0.0) {
            poly.push(add(v[i], scale(v[j] - v[i], h[i] / (h[i] - h[j]))));
        }
    }
    let mut best: Option<(f64, Point3)> = None;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let (a0, w0) = ((p - base).dot(m), (p - base).dot(d));
        let (ca, cw) = ((q - base).dot(m) - a0, (q - base).dot(d) - w0);
        // The edge's span with |w| <= r.
        let (lo, hi) = if cw.abs() < 1e-15 {
            if w0.abs() > r {
                continue;
            }
            (0.0f64, 1.0f64)
        } else {
            let (x, y) = ((-r - w0) / cw, (r - w0) / cw);
            (x.min(y).max(0.0), x.max(y).min(1.0))
        };
        if lo > hi {
            continue;
        }
        let mut ts = vec![lo, hi];
        if cw.abs() >= 1e-15 {
            let ws = (ca * cw).signum() * r * ca.abs() / ca.hypot(cw);
            let t = (ws - w0) / cw;
            if t > lo && t < hi {
                ts.push(t);
            }
        }
        for t in ts {
            let w = w0 + cw * t;
            let top = a0 + ca * t + (r * r - w * w).max(0.0).sqrt();
            if top.is_finite() && best.is_none_or(|b| top > b.0) {
                best = Some((top, add(p, scale(q - p, t))));
            }
        }
    }
    best
}

/// The nearest hit of the ray `p + t e` (`t > 0`) on the facets
/// (Moller-Trumbore), or None.
pub(super) fn ray_hit(p: Point3, e: Point3, facets: &[Triangle]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for f in facets {
        let (e1, e2) = (f.b - f.a, f.c - f.a);
        let q = e.cross(e2);
        let det = e1.dot(q);
        if det.abs() < 1e-15 {
            continue;
        }
        let s = p - f.a;
        let a = s.dot(q) / det;
        let rr = s.cross(e1);
        let b = e.dot(rr) / det;
        let t = e2.dot(rr) / det;
        if a >= 0.0 && b >= 0.0 && a + b <= 1.0 && t > 0.0 && best.is_none_or(|x| t < x) {
            best = Some(t);
        }
    }
    best
}
