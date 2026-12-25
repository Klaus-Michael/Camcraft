//! The small vector helpers of the seated rotary passes (#7523).

use crate::geometry::{Point3, Triangle};

use super::axis::Axis;

/// The largest distance of a facet corner from the axis line.
pub(super) fn part_rho(facets: &[Triangle], ax: &Axis) -> f64 {
    facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| off_axis(ax, q)).filter(|v| v.is_finite()).fold(0.0, f64::max)
}

fn off_axis(ax: &Axis, q: Point3) -> f64 {
    let w = perp(ax, q);
    w.dot(w).sqrt()
}

/// The part of `q`'s offset from the axis square to the axis.
pub(super) fn perp(ax: &Axis, q: Point3) -> Point3 {
    let d = q - ax.origin;
    let s = d.dot(ax.dir) / ax.dir.dot(ax.dir);
    Point3::new(d.x - ax.dir.x * s, d.y - ax.dir.y * s, d.z - ax.dir.z * s)
}

/// The pose a share `u` of the way from `a` to `b` (unit vectors): the
/// great-circle turn the radial letters make.
pub(super) fn slerp(a: Point3, b: Point3, u: f64) -> Point3 {
    let t = a.dot(b).clamp(-1.0, 1.0).acos();
    if t < 1e-12 {
        return a;
    }
    let (ka, kb) = (((1.0 - u) * t).sin() / t.sin(), (u * t).sin() / t.sin());
    Point3::new(a.x * ka + b.x * kb, a.y * ka + b.y * kb, a.z * ka + b.z * kb)
}

pub(super) fn p3(a: [f64; 3]) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

pub(super) fn lerp(a: Point3, b: Point3, u: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u, a.z + (b.z - a.z) * u)
}

pub(super) fn dist(a: Point3, b: Point3) -> f64 {
    (a - b).dot(a - b).sqrt()
}
