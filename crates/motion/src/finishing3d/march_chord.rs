//! The march's step test (#8208). A step of the march becomes one straight
//! move, so the test asks the surface twice: at the curve's own middle, and
//! at the middle of the straight chord. The two are one point on a straight
//! curve. Where the curve bends inside the step they are apart, and the
//! chord crosses ground that the curve's middle never sees. The usual case
//! is a curve that keeps its height around a hill, as a Morph loft does:
//! its middle always agrees with its ends, at any step, while the chord
//! cuts through the hill's side.
//!
//! Provenance: this repository's march laws (`march.rs`) and the geometry
//! of a chord; no vendor material.

use crate::geo2d::Point2;

/// Under this distance between the two middles, mm, the curve is straight
/// and the second question is not asked. A line's two middles differ by
/// float noise only, so each raster and radial line keeps every move. Under
/// it a bend moves the chord by less than 0.001 mm times the slope.
pub(super) const STRAIGHT: f64 = 0.001;

/// How far the chord from `a` to `b` is off the surface, mm: the larger
/// difference between `z`, the height of the chord's middle, and the
/// surface at the curve's middle `m` and at the chord's middle. Infinite
/// where one of them has no ground: the step straddles an edge. When the
/// first answer is over `eps` the step is refused already, and the second
/// is not asked.
pub(super) fn off(a: Point2, m: Point2, b: Point2, z: f64, eps: f64, ask: &impl Fn(Point2) -> Option<f64>) -> f64 {
    let at = |q: Point2| ask(q).map_or(f64::INFINITY, |c| (c - z).abs());
    let on_curve = at(m);
    let mid = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    if on_curve > eps || (mid.x - m.x).hypot(mid.y - m.y) <= STRAIGHT {
        return on_curve;
    }
    on_curve.max(at(mid))
}
