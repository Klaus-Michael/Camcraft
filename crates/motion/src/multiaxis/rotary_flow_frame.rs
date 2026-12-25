//! The station frame of the Rotary Flow kernel (#2824, #6037): the one
//! law that turns a cylindrical station `(th, v, rho)` into a world
//! ball centre, its inverse, and the tool axis a station stands under.
//!
//! The frame carries a LATERAL SHIFT `d` (#6037): the ball centre
//! stands at `origin + v·dir + rho·u(th) + d·n(th)`, where
//! `u(th) = e1·cos th + e2·sin th` is the station radial and
//! `n(th) = dir x u(th) = e2·cos th - e1·sin th` the tangent of the
//! turn. The tool axis stays parallel to `u(th)`: on a vertical-tool
//! 4th axis the spindle holds its Z line and the ball sits `d` to the
//! front or the back of the part axis, so the contact lands on the
//! side of the ball, not on its tip. `rho` is the RADIAL COMPONENT of
//! the centre (along the tool axis); the centre's distance from the
//! axis line is `hypot(rho, d)`. With `d = 0` every function below is
//! the unshifted law, expression for expression (the Lift digest pins
//! it bit for bit).
//!
//! Provenance: the Y-offset (off-centre) ball position of 4-axis
//! wrapped milling from general machining practice; the inverse is
//! elementary plane geometry (a rotation of `(rho, d)` by `th`). Our
//! own composition. No vendor material consulted.

use crate::cl::normalize_axis;
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::axis::Axis;
use super::retip::radial_at;
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_flow_pass::{PassOut, Walk};
use super::rotary_flow_unwrap::Basis;

/// The world point of a cylindrical station about the axis: the
/// radial component `rho` along `u(th)`, the frame's lateral shift
/// along `n(th)`, the station `v` along the axis. The turn is read by
/// `det_trig` (#6919), so a station has the same bits on every host.
pub(super) fn station(ax: &Axis, b: &Basis, th: f64, v: f64, rho: f64) -> Point3 {
    let (s, c) = crate::det_trig::sin_cos(th);
    let rad = Point3::new(
        b.e1.x * c + b.e2.x * s,
        b.e1.y * c + b.e2.y * s,
        b.e1.z * c + b.e2.z * s,
    );
    let p = Point3::new(
        ax.origin.x + rad.x * rho + ax.dir.x * v,
        ax.origin.y + rad.y * rho + ax.dir.y * v,
        ax.origin.z + rad.z * rho + ax.dir.z * v,
    );
    if b.shift == 0.0 {
        return p;
    }
    let d = b.shift;
    Point3::new(
        p.x + (b.e2.x * c - b.e1.x * s) * d,
        p.y + (b.e2.y * c - b.e1.y * s) * d,
        p.z + (b.e2.z * c - b.e1.z * s) * d,
    )
}

/// The (station, azimuth, radial component) of a world point about
/// the axis - the inverse of [`station`] for a centre at a radial
/// component `rho >= 0`. The radius is `None` on the axis line itself
/// (unshifted), or where the point stands nearer the axis than the
/// shift reaches (shifted: no station of this frame holds it). The
/// azimuth is read by `det_trig` (#6919).
pub(super) fn cyl_of(ax: &Axis, b: &Basis, q: Point3) -> (f64, f64, Option<f64>) {
    let d = q - ax.origin;
    let v = d.dot(ax.dir);
    let w = d - Point3::new(ax.dir.x * v, ax.dir.y * v, ax.dir.z * v);
    let az = crate::det_trig::atan2(w.dot(b.e2), w.dot(b.e1));
    if b.shift == 0.0 {
        let rho = w.dot(w).sqrt();
        return (v, az, (rho > 1e-12).then_some(rho));
    }
    // `w` is `(rho, d)` turned by `th` in the (e1, e2) plane: its own
    // azimuth is `th + atan2(d, rho)`.
    let rho2 = w.dot(w) - b.shift * b.shift;
    if !(rho2.is_finite() && rho2 >= 0.0) {
        return (v, az, None);
    }
    let rho = rho2.sqrt();
    (v, az - crate::det_trig::atan2(b.shift, rho), Some(rho))
}

/// The tool axis a ball centre `w` stands under: the station radial
/// `u(th)` of its own station. Unshifted, that is the radial through
/// `w` itself (`retip::radial_at`, None on the axis line); shifted, the
/// radial of the station `cyl_of` reads back, None where no station of
/// the frame holds `w`.
pub(super) fn station_radial(ax: &Axis, b: &Basis, w: Point3) -> Option<[f64; 3]> {
    if b.shift == 0.0 {
        return radial_at(ax, w);
    }
    let (_, th, rho) = cyl_of(ax, b, w);
    rho?;
    let (s, c) = crate::det_trig::sin_cos(th);
    normalize_axis([
        b.e1.x * c + b.e2.x * s,
        b.e1.y * c + b.e2.y * s,
        b.e1.z * c + b.e2.z * s,
    ])
}

/// The tool axis the cut stands under at ball centre `w`: the frame's
/// flat-face law (#7344, `rotary_flow_flat`) inside a flat's zone, the
/// [`station_radial`] everywhere else.
pub(super) fn tool_axis(ax: &Axis, b: &Basis, w: Point3) -> Option<[f64; 3]> {
    b.flats.as_ref().and_then(|law| law.pose(ax, b, w)).or_else(|| station_radial(ax, b, w))
}

/// Whether the flat-face law (#7344) poses either end of `p0 -> p1`.
pub(super) fn law_posed(ax: &Axis, b: &Basis, p0: Point3, p1: Point3) -> bool {
    b.flats.as_ref().is_some_and(|l| l.pose(ax, b, p0).is_some() || l.pose(ax, b, p1).is_some())
}

/// Whether the chord `p0 -> p1` turns the cut pose within its share of
/// the budget (#7169): the swept-ball guard charges the drift of the
/// blend between the two cut poses ([`tool_axis`]: the station radial,
/// or the flat-face law of #7344), `r (1 - cos(turn / 2))`, on top of
/// the ball radius, and the walk's stations stand only `tol` off
/// the part. Half the budget is the share - the azimuth step of
/// `densify_sides` (#6076). No frame (a walker whose pose is not the
/// station radial), or an end with no radial (the emitter refuses that
/// station by name), leaves the walk's other tests alone.
pub(super) fn chord_turn_fits(
    frame: Option<(&Axis, &Basis)>,
    p0: Point3,
    p1: Point3,
    r: f64,
    tol: f64,
) -> bool {
    let Some((ax, b)) = frame else {
        return true;
    };
    match (tool_axis(ax, b, p0), tool_axis(ax, b, p1)) {
        (Some(a), Some(c)) => axis_drift(a, c, r) <= 0.5 * tol,
        _ => true,
    }
}

/// How far the midpoint station `pm` of the chord `p0 -> p1` stands
/// off it: off the chord's midpoint, as the walk has always read it,
/// except on a chord the flat-face law freezes (#7344, both ends on
/// one flat's frozen span), where it is the distance off the chord
/// itself. A flat's stations all stand on its offset line, but the
/// blend in `(th, v, rho)` spaces them unevenly along it: the midpoint
/// read would split a straight chord for its spacing alone.
pub(super) fn chord_dev(frame: Option<(&Axis, &Basis)>, p0: Point3, p1: Point3, pm: Point3) -> f64 {
    let frozen = frame.is_some_and(|(ax, b)| b.flats.as_ref().is_some_and(|l| l.frozen(ax, b, p0, p1)));
    if frozen {
        return seg_off(p0, p1, pm);
    }
    let mid = Point3::new(
        0.5 * (p0.x + p1.x),
        0.5 * (p0.y + p1.y),
        0.5 * (p0.z + p1.z),
    );
    let d = pm - mid;
    d.dot(d).sqrt()
}

/// The distance of `q` off the segment `p0 -> p1`.
pub(super) fn seg_off(p0: Point3, p1: Point3, q: Point3) -> f64 {
    let d = p1 - p0;
    let l2 = d.dot(d);
    let t = if l2 > 0.0 { ((q - p0).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let off = q - Point3::new(p0.x + d.x * t, p0.y + d.y * t, p0.z + d.z * t);
    off.dot(off).sqrt()
}

/// A chord walk under the frame whose station radial is the cut pose
/// (#7169): its chords are split also until their pose turn fits
/// ([`chord_turn_fits`]). The Rotary Flow walkers walk so; a bare
/// [`Walk`] (Rotary Guided) walks with no frame.
pub(super) struct Framed<'a> {
    walk: &'a Walk<'a>,
    frame: (&'a Axis, &'a Basis),
}

impl Walk<'_> {
    /// This walk under the frame `(ax, b)`.
    pub(super) fn framed<'b>(&'b self, ax: &'b Axis, b: &'b Basis) -> Framed<'b> {
        Framed { walk: self, frame: (ax, b) }
    }

    /// [`Walk::flatten_framed`] with no pose frame.
    pub(super) fn flatten(&self, x0: f64, p0: Point3, x1: f64, p1: Point3, depth: u32, out: &mut PassOut) -> Result<(), GenError> {
        self.flatten_framed(None, (x0, p0), (x1, p1), depth, out)
    }
}

impl Framed<'_> {
    /// [`Walk::flatten`] under the frame.
    pub(super) fn flatten(&self, x0: f64, p0: Point3, x1: f64, p1: Point3, depth: u32, out: &mut PassOut) -> Result<(), GenError> {
        self.walk.flatten_framed(Some(self.frame), (x0, p0), (x1, p1), depth, out)
    }

    /// Join each run of walked chords that one flat freezes (#7344) into
    /// one chord: the walk splits its knot spans in halves, so a flat
    /// between two round stations comes out as a few frozen pieces.
    /// A run from station `i` to `j` joins when every station between
    /// stands on the same flat's frozen span and within `tol` of the
    /// joined chord, and the joined chord's swept ball keeps the walk's
    /// own `r + tol / 2`. No flat law leaves the stations as walked.
    pub(super) fn merge_frozen(&self, out: &mut PassOut) {
        let (ax, b) = self.frame;
        let Some(law) = b.flats.as_ref() else {
            return;
        };
        let (c, w) = (&out.centers, self.walk);
        let joins = |i: usize, j: usize| {
            law.frozen(ax, b, c[i], c[j])
                && (i + 1..j).all(|k| law.frozen(ax, b, c[i], c[k]) && seg_off(c[i], c[j], c[k]) <= w.tol)
                && w.sweep(c[i], c[j]) >= w.r + 0.5 * w.tol
        };
        let mut keep = Vec::with_capacity(c.len());
        let mut i = 0;
        while i < c.len() {
            keep.push(c[i]);
            let mut j = i + 1;
            while j + 1 < c.len() && joins(i, j + 1) {
                j += 1;
            }
            i = j;
        }
        out.centers = keep;
    }
}

/// The distance from the axis line of a centre at radial component
/// `rho`: `rho` itself unshifted, `hypot(rho, d)` shifted - the radius
/// of the circle a station index turns the centre on.
pub(super) fn turn_radius(b: &Basis, rho: f64) -> f64 {
    if b.shift == 0.0 {
        rho
    } else {
        rho.hypot(b.shift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(shift: f64) -> (Axis, Basis) {
        let ax = Axis { origin: Point3::new(1.0, -2.0, 3.0), dir: Point3::new(1.0, 0.0, 0.0) };
        let mut b = super::super::rotary_flow_unwrap::basis(&ax).unwrap();
        b.shift = shift;
        (ax, b)
    }

    #[test]
    fn the_shifted_station_reads_back_its_own_coordinates() {
        for d in [-4.0, -0.5, 0.0, 0.5, 4.0] {
            let (ax, b) = frame(d);
            for (th, v, rho) in [(0.3, 2.0, 7.0), (-2.9, -1.0, 0.25), (3.1, 0.0, 12.0)] {
                let q = station(&ax, &b, th, v, rho);
                let (v2, th2, rho2) = cyl_of(&ax, &b, q);
                let rho2 = rho2.unwrap();
                assert!((v2 - v).abs() < 1e-12 && (rho2 - rho).abs() < 1e-9, "d {d}: {v2} {rho2}");
                let dth = (th2 - th + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                assert!(dth.abs() < 1e-12, "d {d}: azimuth {th2} for {th}");
                let dist = (q - ax.origin - Point3::new(v, 0.0, 0.0)).dot(q - ax.origin - Point3::new(v, 0.0, 0.0));
                assert!((dist.sqrt() - turn_radius(&b, rho)).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_shifted_tool_axis_stays_parallel_to_the_station_radial() {
        let (ax, b) = frame(3.0);
        let q = station(&ax, &b, 0.7, 1.0, 9.0);
        let u = station_radial(&ax, &b, q).unwrap();
        let (s, c) = 0.7f64.sin_cos();
        let want = [b.e1.x * c + b.e2.x * s, b.e1.y * c + b.e2.y * s, b.e1.z * c + b.e2.z * s];
        for k in 0..3 {
            assert!((u[k] - want[k]).abs() < 1e-12, "{u:?} against {want:?}");
        }
        // The centre stands off the radial line through the axis by
        // exactly the shift, along dir x u.
        let n = ax.dir.cross(Point3::new(want[0], want[1], want[2]));
        let off = (q - ax.origin).dot(n);
        assert!((off - 3.0).abs() < 1e-12, "lateral offset {off}");
    }

    #[test]
    fn a_point_inside_the_shift_has_no_station() {
        let (ax, b) = frame(5.0);
        let q = Point3::new(1.0, -2.0, 3.0 + 4.0); // 4 mm off the axis
        assert_eq!(cyl_of(&ax, &b, q).2, None);
        assert_eq!(station_radial(&ax, &b, q), None);
    }
}
