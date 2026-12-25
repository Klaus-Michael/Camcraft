//! The flat-tool drop swept along a straight move at one pose (#7523):
//! the deepest one body of the cutter reaches into one triangle while its
//! tip slides from one point to another without turning.
//!
//! In the tool frame of the start (tip at the origin, axis `z`), the
//! cutter moved by `u d` holds a point `P` when `q(P - u d) <= R` and
//! `z(P) - u d_z >= beta(q(P - u d))`. The reach `z - u d_z - beta(q(P -
//! u d))` is concave in `(P, u)` jointly - linear less a convex rising
//! function of a norm of an affine map - on the convex set where the
//! triangle meets the moving cylinder, so its largest value over the
//! triangle is a concave function of `u` on an interval: the interval is
//! found by halving from the nearest approach of the moving axis, and
//! the peak by a golden-section search over the drop's own law at each
//! `u` ([`super::rotary_shaped_body::body_top`]).

use crate::geometry::Point3;

use super::rotary_shaped_body::{body_top, golden, inside, Body};

/// Bisection steps for an end of the interval: it shrinks to 2^-60.
const HALVINGS: usize = 60;

/// Does the largest `z - beta(q)` of body `b` over the triangle `v`
/// (tool frame at the start) as the cutter moves by `u d`, `u` in
/// `[0, 1]`, rise over `allow`? Never when the triangle does not meet the
/// body's cylinder, nor when its highest point over the move less the
/// bottom at its nearest approach to the tool axis does not.
pub(super) fn swept_over(v: &[Point3; 3], d: Point3, b: &Body, allow: f64) -> bool {
    let high = v.iter().map(|p| p.z.max(p.z - d.z)).fold(f64::NEG_INFINITY, f64::max);
    if high - b.b0 <= allow {
        return false;
    }
    let at = |u: f64| v.map(|p| Point3::new(p.x - u * d.x, p.y - u * d.y, p.z - u * d.z));
    let gap = |u: f64| gap(&at(u));
    let near = nearest(v, d);
    if near.1 > b.rho {
        return false;
    }
    if high - b.beta(near.1) <= allow {
        return false;
    }
    let meets = |u: f64| gap(u) <= b.rho;
    let end = |mut yes: f64, mut no: f64| {
        if meets(no) {
            return no;
        }
        for _ in 0..HALVINGS {
            let m = 0.5 * (yes + no);
            if meets(m) { yes = m } else { no = m }
        }
        yes
    };
    let (lo, hi) = (end(near.0, 0.0), end(near.0, 1.0));
    let reach = |u: f64| body_top(&at(u), b, None).unwrap_or(f64::NEG_INFINITY);
    if reach(lo).max(reach(hi)) > allow {
        return true;
    }
    hi > lo && golden(reach, lo, hi).1 > allow
}

/// The distance from the tool axis to the triangle `v` seen along `z`.
fn gap(v: &[Point3; 3]) -> f64 {
    if inside(v, 0.0, 0.0) {
        return 0.0;
    }
    (0..3)
        .map(|k| {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let dd = dx * dx + dy * dy;
            let s = if dd > 0.0 { (-(a.x * dx + a.y * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
            let (x, y) = (a.x + dx * s, a.y + dy * s);
            (x * x + y * y).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Where on the slide `[0, 1]` the tool axis, moving by `d`, comes nearest
/// to the triangle `v` seen along `z`, and how near: the distance of a
/// segment and a triangle in the plane. Unless they cross it is reached
/// at an end of the slide or at a corner of the triangle.
fn nearest(v: &[Point3; 3], d: Point3) -> (f64, f64) {
    let moved = v.map(|p| Point3::new(p.x - d.x, p.y - d.y, p.z));
    let mut best = (0.0, gap(v));
    let mut take = |u: f64, g: f64| {
        if g < best.1 {
            best = (u, g);
        }
    };
    take(1.0, gap(&moved));
    let dd = d.x * d.x + d.y * d.y;
    if dd <= 0.0 {
        return best;
    }
    for k in 0..3 {
        let (a, b) = (v[k], v[(k + 1) % 3]);
        let u = ((a.x * d.x + a.y * d.y) / dd).clamp(0.0, 1.0);
        take(u, (a.x - u * d.x).hypot(a.y - u * d.y));
        let (ex, ey) = (b.x - a.x, b.y - a.y);
        let den = d.x * ey - d.y * ex;
        if den != 0.0 {
            let (u, s) = ((a.x * ey - a.y * ex) / den, (a.x * d.y - a.y * d.x) / den);
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&s) {
                take(u, 0.0);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nearest approach against a dense walk of the slide: triangles
    /// it crosses, passes by a corner, by an edge and by an end.
    #[test]
    fn the_nearest_approach_is_that_of_a_dense_walk() {
        let mut seed = 7u64;
        let mut draw = |span: f64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * span
        };
        let (mut crossed, mut passed) = (0, 0);
        for _ in 0..400 {
            let v = [0; 3].map(|_| Point3::new(draw(8.0), draw(8.0), draw(8.0)));
            let d = Point3::new(draw(10.0), draw(10.0), draw(10.0));
            let at = |u: f64| gap(&v.map(|p| Point3::new(p.x - u * d.x, p.y - u * d.y, p.z)));
            let (u, g) = nearest(&v, d);
            let walked = (0..=2000).map(|k| at(f64::from(k) / 2000.0)).fold(f64::INFINITY, f64::min);
            assert!((0.0..=1.0).contains(&u) && (at(u) - g).abs() < 1e-9, "{v:?} {d:?}: {g} is not the gap at {u}");
            assert!(g <= walked + 1e-9 && walked <= g + 5e-3, "{v:?} {d:?}: {g} against {walked}");
            if g == 0.0 { crossed += 1 } else { passed += 1 }
        }
        assert!(crossed > 50 && passed > 50, "{crossed} crossed, {passed} passed");
    }
}
