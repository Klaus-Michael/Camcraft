//! Implements the ray cast of the boundary field (#4895 step a3, design 4.1): the first hit of each ray from S on the edges of the clearing region, by the parametric line-segment intersection (O'Rourke, Computational Geometry in C, 1998, 7.2), with the exact circle of a corner round where the hit falls in a corner.

use super::{CornerPlace, FIELD_GEOMETRY, FIELD_TOO_LARGE, FieldInput, Hit, MAX_FIELD_EDGES, Ray};
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, Point2, Region, seg_dist};
use std::f64::consts::TAU;

/// The slack of the segment parameter at an end point: a ray through a
/// vertex hits one of its two edges.
const END_SLACK: f64 = 1e-12;

type Edge = (Point2, Point2, Hit);

/// What the rays meet: the piece of S, its opening, the corner places and
/// the pieces that the opening cuts off that are no place.
pub(super) struct Walls<'a> {
    pub piece: &'a Region,
    pub open: &'a Region,
    pub places: &'a [CornerPlace],
    pub cut: &'a [Region],
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn edges(r: &Region) -> Vec<Edge> {
    let mut out = Vec::new();
    for l in r.loops() {
        let kind = if l.is_ccw() { Hit::Wall } else { Hit::Island };
        let pts = l.points();
        out.extend(pts.iter().zip(pts.iter().cycle().skip(1)).map(|(a, b)| (*a, *b, kind)));
    }
    out
}

fn first_hit(edges: &[Edge], at: Point2, u: Point2) -> Option<(f64, Hit)> {
    let mut best: Option<(f64, Hit)> = None;
    for &(a, b, kind) in edges {
        let d = Point2::new(b.x - a.x, b.y - a.y);
        let den = cross(u, d);
        if den == 0.0 {
            continue;
        }
        let q = Point2::new(a.x - at.x, a.y - at.y);
        let (t, w) = (cross(q, d) / den, cross(q, u) / den);
        if t >= 0.0 && (-END_SLACK..=1.0 + END_SLACK).contains(&w) && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, kind));
        }
    }
    best.filter(|(t, _)| t.is_finite())
}

/// The far hit of the ray on the circle `c`, `rho`: where it leaves the
/// circle toward the vertex of the corner.
fn far_root(at: Point2, u: Point2, c: Point2, rho: f64) -> Option<f64> {
    let q = Point2::new(at.x - c.x, at.y - c.y);
    let b = u.x * q.x + u.y * q.y;
    let disc = b * b - (q.x * q.x + q.y * q.y - rho * rho);
    let t = -b + disc.max(0.0).sqrt();
    (disc >= 0.0 && t > 0.0).then_some(t)
}

/// The rays of `input` from `at`, capped.
pub(super) fn cast(w: &Walls<'_>, at: Point2, input: &FieldInput) -> Result<Vec<Ray>, Refusal> {
    let (pe, oe) = (edges(w.piece), edges(w.open));
    if pe.len().saturating_add(oe.len()) > MAX_FIELD_EDGES {
        return Err(Refusal::new(Stage::Boundary, FIELD_TOO_LARGE).fix("split the selection or coarsen its curves"));
    }
    let lost = || Refusal::new(Stage::Boundary, FIELD_GEOMETRY).at(at);
    let n = input.rays;
    let mut rays = Vec::with_capacity(n);
    for k in 0..n {
        #[allow(clippy::cast_precision_loss)] // k and n are at most MAX_RAYS
        let phi = TAU * k as f64 / n as f64;
        let u = Point2::new(phi.cos(), phi.sin());
        let (mut t, mut kind) = first_hit(&pe, at, u).ok_or_else(lost)?;
        let h = Point2::new(at.x + t * u.x, at.y + t * u.y);
        let corner = w.places.iter().find(|c| c.tangents().iter().any(|tp| seg_dist(h, c.vertex(), *tp) <= KERNEL_TOL));
        if let Some(c) = corner {
            t = far_root(at, u, c.centre(), input.corner_round).unwrap_or(t);
        } else {
            let back = Point2::new(h.x - 2.0 * input.tol * u.x, h.y - 2.0 * input.tol * u.y);
            if w.cut.iter().any(|s| s.contains(back)) {
                (t, kind) = first_hit(&oe, at, u).ok_or_else(lost)?;
            }
        }
        let ray = match input.cap {
            Some(cap) if cap < t => Ray { phi, r: cap, hit: Hit::Cap },
            _ => Ray { phi, r: t, hit: kind },
        };
        rays.push(ray);
    }
    Ok(rays)
}
