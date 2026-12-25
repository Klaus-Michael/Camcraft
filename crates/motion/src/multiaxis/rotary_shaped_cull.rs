//! The cheap cull of the flat-tool drop (#7523): which facets can hold
//! a point inside a cutter at all, before the exact law reads them.
//!
//! Each facet keeps a bounding sphere and the arc of azimuths about the
//! rotary axis it spans. A cutter whose tip stands at `tip` with its axis
//! along the pose `a` (square to the rotary axis) holds only points
//! whose azimuth lies within `atan2(|beta| + W, alpha - m)` of the
//! pose's: `alpha` and `beta` are the tip's offset from the axis along
//! the pose and across it, `W` the widest body and `m` how far its bottom
//! is lowered below the tip. A facet whose arc misses that window, or
//! whose sphere misses the cutter's cylinder, holds no such point.

use crate::geometry::Point3;
use std::f64::consts::PI;

/// A facet's bounds for the cull.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bound {
    centre: Point3,
    radius: f64,
    /// The middle azimuth of the facet's arc, radians.
    mid: f64,
    /// Half the arc; `PI` or more when the facet nears the axis.
    half: f64,
}

/// The frame the azimuths are read in: the axis's origin and two unit
/// directions square to it and to each other.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) origin: Point3,
    pub(super) dir: Point3,
    e1: Point3,
    e2: Point3,
}

impl Frame {
    /// The frame about the unit `dir` through `origin`.
    pub(super) fn new(origin: Point3, dir: Point3) -> Self {
        let pick = if dir.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
        let k = pick.dot(dir);
        let e1 = unit(Point3::new(pick.x - dir.x * k, pick.y - dir.y * k, pick.z - dir.z * k));
        Self { origin, dir, e1, e2: dir.cross(e1) }
    }

    fn flat(&self, q: Point3) -> (f64, f64) {
        let d = q - self.origin;
        (d.dot(self.e1), d.dot(self.e2))
    }

    /// The bounds of the facet `v`.
    pub(super) fn bound(&self, v: &[Point3; 3]) -> Bound {
        let centre = Point3::new((v[0].x + v[1].x + v[2].x) / 3.0, (v[0].y + v[1].y + v[2].y) / 3.0, (v[0].z + v[1].z + v[2].z) / 3.0);
        let radius = v.iter().map(|&q| (q - centre).dot(q - centre).sqrt()).fold(0.0, f64::max);
        let full = Bound { centre, radius, mid: 0.0, half: PI };
        let flat = v.map(|q| self.flat(q));
        if flat.iter().any(|&(x, y)| x.hypot(y) <= 1e-9) {
            return full;
        }
        let t0 = flat[0].1.atan2(flat[0].0);
        let off = flat.map(|(x, y)| wrap(y.atan2(x) - t0));
        let (lo, hi) = (off.iter().copied().fold(0.0, f64::min), off.iter().copied().fold(0.0, f64::max));
        // Within a half circle short of PI the facet stays off the axis and
        // its arc is the one its corners span.
        if hi - lo >= PI - 1e-6 {
            return full;
        }
        Bound { centre, radius, mid: t0 + 0.5 * (lo + hi), half: 0.5 * (hi - lo) }
    }

    /// The cutter's window for a tip at `tip`, pose `a`, widest body
    /// `wide` and bottom lowered `down` below the tip: the pose's azimuth
    /// and the window's half width (`PI` when the cutter reaches the axis).
    pub(super) fn window(&self, tip: Point3, a: Point3, wide: f64, down: f64) -> (f64, f64) {
        self.window_over(tip, tip, a, wide, down)
    }

    /// The window of the cutter held at pose `a` while its tip slides
    /// from `ta` to `tb`: the tip's offsets along the pose and across it
    /// change linearly, so the ends bound them.
    pub(super) fn window_over(&self, ta: Point3, tb: Point3, a: Point3, wide: f64, down: f64) -> (f64, f64) {
        let (ax, ay) = (a.dot(self.e1), a.dot(self.e2));
        let ab = |tip: Point3| {
            let (tx, ty) = self.flat(tip);
            (tx * ax + ty * ay, (ty * ax - tx * ay).abs())
        };
        let ((a0, b0), (a1, b1)) = (ab(ta), ab(tb));
        let (alpha, beta) = (a0.min(a1), b0.max(b1));
        let half = if alpha - down > 1e-9 { (beta + wide).atan2(alpha - down) } else { PI };
        (ay.atan2(ax), half)
    }
}

impl Bound {
    /// The facet's arc: its middle azimuth and half its width.
    pub(super) fn arc(&self) -> (f64, f64) {
        (self.mid, self.half)
    }

    /// Does the facet's arc meet the window of half width `half` about `az`?
    pub(super) fn in_window(&self, (az, half): (f64, f64)) -> bool {
        self.half + half >= PI || wrap(self.mid - az).abs() <= self.half + half
    }

    /// Can the facet hold a point inside a cutter of half width `reach`
    /// standing at `tip` along `a`, whose window is `(az, half)`?
    pub(super) fn meets(&self, tip: Point3, a: Point3, reach: f64, (az, half): (f64, f64)) -> bool {
        if !self.in_window((az, half)) {
            return false;
        }
        let d = self.centre - tip;
        let z = d.dot(a);
        (d.dot(d) - z * z).max(0.0).sqrt() <= reach + self.radius
    }

    /// As [`Bound::meets`] for the cutter held at pose `a` while its tip
    /// slides from `ta` to `tb`: the sphere is measured square to the pose
    /// from the tip's path.
    pub(super) fn meets_slide(&self, ta: Point3, tb: Point3, a: Point3, reach: f64, (az, half): (f64, f64)) -> bool {
        if !self.in_window((az, half)) {
            return false;
        }
        let flat = |d: Point3| {
            let z = d.dot(a);
            Point3::new(d.x - a.x * z, d.y - a.y * z, d.z - a.z * z)
        };
        let (c, d) = (flat(self.centre - ta), flat(tb - ta));
        let dd = d.dot(d);
        let s = if dd > 0.0 { (c.dot(d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let off = Point3::new(c.x - d.x * s, c.y - d.y * s, c.z - d.z * s);
        off.dot(off).sqrt() <= reach + self.radius
    }

    /// The highest any point of the facet stands along `a` over `tip`.
    pub(super) fn top(&self, tip: Point3, a: Point3) -> f64 {
        (self.centre - tip).dot(a) + self.radius
    }
}

/// `t` wrapped into `(-PI, PI]`.
fn wrap(t: f64) -> f64 {
    let w = t.rem_euclid(2.0 * PI);
    if w > PI { w - 2.0 * PI } else { w }
}

fn unit(v: Point3) -> Point3 {
    let l = v.dot(v).sqrt();
    Point3::new(v.x / l, v.y / l, v.z / l)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0))
    }

    #[test]
    fn a_facet_on_the_far_side_of_the_bar_is_culled_and_a_near_one_kept() {
        let f = frame();
        let near = f.bound(&[Point3::new(0.0, -1.0, 10.0), Point3::new(1.0, 1.0, 10.0), Point3::new(0.0, 1.0, 10.0)]);
        let far = f.bound(&[Point3::new(0.0, -1.0, -10.0), Point3::new(1.0, 1.0, -10.0), Point3::new(0.0, 1.0, -10.0)]);
        let (tip, a) = (Point3::new(0.5, 0.0, 10.0), Point3::new(0.0, 0.0, 1.0));
        let win = f.window(tip, a, 3.0, 0.0);
        assert!(near.meets(tip, a, 3.0, win));
        assert!(!far.meets(tip, a, 3.0, win));
    }

    #[test]
    fn a_facet_across_the_axis_and_a_cutter_reaching_it_cull_nothing_by_azimuth() {
        let f = frame();
        let cap = f.bound(&[Point3::new(0.0, -5.0, -5.0), Point3::new(0.0, 5.0, -5.0), Point3::new(0.0, 0.0, 5.0)]);
        assert!(cap.half >= PI);
        let (tip, a) = (Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, 1.0));
        assert!(f.window(tip, a, 3.0, 2.0).1 >= PI);
    }
}
