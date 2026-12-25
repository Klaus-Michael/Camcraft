//! The cut-sense law of Rotary Flow (#6288): `climb` makes every
//! cutting pass a climb cut, its clear a conventional cut - read from
//! the pass's own geometry, never from the order the guide chains
//! were picked in.
//!
//! The law. The spindle turns M3: clockwise seen from the spindle, so
//! its angular velocity is `-a`, with `a` the tool axis from tip to
//! spindle (the pose the emitter states: `tool_axis`). The cutting edge at
//! an engagement offset `c` from the ball centre moves along `-a x c`.
//! Climb (down) milling is that edge moving against the tool's travel
//! `t` over the part - with the part's own feed under the tool - so
//! the chip starts thick and ends at zero: `(-a x c) . t < 0`, which is
//! `det[a, c, t] > 0`. The travel `t` is the ball centre's motion in
//! the PART frame - the A turn times the radius plus the axial travel,
//! however the post signs A - so the posted motion carries the same
//! sense.
//!
//! The engagement `c`: a ball posed along the surface normal cuts the
//! stock on the UNCUT side of the pass - the side the band advances
//! to, the developed band direction from the first guide to the
//! second (`band_shape`), the same reading one-way raster finishing
//! takes. Where that side reads no sense - the band advances along the
//! tool axis, or along the travel itself - the contact's own side
//! decides: the mesh's closest point to the ball centre, off the tool
//! axis where the ball rides on its flank. A pass where neither reads
//! a sense is refused by name, never posted at a guessed sense.
//!
//! Provenance: up/down (conventional/climb) milling as defined in
//! public machining handbooks - the cutter's rotation against or with
//! the feed at the engagement, chip thickness from maximum to zero in
//! climb; the stepover-side reading of one-way ball finishing from
//! general CAM practice. The vector composition is our own. No vendor
//! material consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow_frame::{cyl_of, tool_axis};
use super::rotary_flow_unwrap::Basis;

/// The smallest length-weighted mean of `det[a, c, t] / |t|` that
/// states a sense: below it the pass's travel turns the edge neither
/// with nor against the part (the sine of a 0.06 degree crossing).
const SENSE_FLOOR: f64 = 1e-3;

/// The band a pass family is read on: the frame, the mesh, the ball
/// and the band's developed advance.
pub(super) struct SenseCtx<'a> {
    pub ax: &'a Axis,
    pub basis: &'a Basis,
    pub facets: &'a [Triangle],
    pub boxes: &'a [[f64; 6]],
    pub r: f64,
    /// The band's developed advance `(R dtheta, dv)`, unit length, or
    /// `None` when the mean offset is dust against the band's width (a
    /// band that advances along the tool axis, not across the skin).
    adv: Option<(f64, f64)>,
}

impl<'a> SenseCtx<'a> {
    pub fn new(
        ax: &'a Axis,
        basis: &'a Basis,
        facets: &'a [Triangle],
        boxes: &'a [[f64; 6]],
        r: f64,
        dir: (f64, f64),
        width: f64,
    ) -> Self {
        let l = dir.0.hypot(dir.1);
        let adv = (l.is_finite() && l > SENSE_FLOOR * width).then(|| (dir.0 / l, dir.1 / l));
        SenseCtx { ax, basis, facets, boxes, r, adv }
    }

    /// The uncut side at a ball centre: the developed advance turned
    /// into the world at the centre's own azimuth (`s` along the turn
    /// tangent `dir x u(th)`, `v` along the axis).
    fn uncut(&self, w: Point3) -> Option<Point3> {
        let (ds, dv) = self.adv?;
        let (_, th, _) = cyl_of(self.ax, self.basis, w);
        let (s, c) = crate::det_trig::sin_cos(th);
        let (e1, e2, d) = (self.basis.e1, self.basis.e2, self.ax.dir);
        Some(Point3::new(
            (e2.x * c - e1.x * s) * ds + d.x * dv,
            (e2.y * c - e1.y * s) * ds + d.y * dv,
            (e2.z * c - e1.z * s) * ds + d.z * dv,
        ))
    }

    /// The contact side at a ball centre: the unit offset to the
    /// mesh's closest point among the facets within two radii.
    fn contact(&self, w: Point3) -> Option<Point3> {
        let reach = 2.0 * self.r;
        let mut best: Option<(f64, Point3)> = None;
        for (f, b) in self.facets.iter().zip(self.boxes) {
            if w.x + reach < b[0] || w.x - reach > b[3] || w.y + reach < b[1] || w.y - reach > b[4]
                || w.z + reach < b[2] || w.z - reach > b[5]
            {
                continue;
            }
            let d = closest_pt_tri(w, &[f.a, f.b, f.c]) - w;
            let l = d.dot(d);
            if best.is_none_or(|(bl, _)| l < bl) {
                best = Some((l, d));
            }
        }
        let (l, d) = best?;
        let l = l.sqrt();
        (l > 1e-12).then(|| Point3::new(d.x / l, d.y / l, d.z / l))
    }

    /// The pass's mean `det[a, side, t] / |t|`, weighted by length,
    /// for one engagement side reading.
    fn mean(&self, centers: &[Point3], side: impl Fn(Point3) -> Option<Point3>) -> f64 {
        let (mut s, mut len) = (0.0, 0.0);
        for w in centers.windows(2) {
            let t = w[1] - w[0];
            len += t.dot(t).sqrt();
            let (Some(a), Some(c)) = (tool_axis(self.ax, self.basis, w[0]), side(w[0])) else {
                continue;
            };
            s += Point3::new(a[0], a[1], a[2]).dot(c.cross(t));
        }
        if len > 0.0 { s / len } else { 0.0 }
    }

    /// The sense the pass cuts walked as given: `Some(true)` climb,
    /// `Some(false)` conventional, `None` when neither the uncut side
    /// nor the contact side reads one.
    pub fn climb_as_walked(&self, centers: &[Point3]) -> Option<bool> {
        let s = self.mean(centers, |w| self.uncut(w));
        if s.abs() > SENSE_FLOOR {
            return Some(s > 0.0);
        }
        let s = self.mean(centers, |w| self.contact(w));
        (s.abs() > SENSE_FLOOR).then_some(s > 0.0)
    }
}

fn word(climb: bool) -> &'static str {
    if climb { "climb" } else { "conventional" }
}

/// The refusal of a pass that states no sense.
fn no_sense(what: &str, at: Point3) -> GenError {
    GenError::invalid_at(
        format!(
            "Rotary Flow: {what} states no cut sense - its travel neither crosses the band's \
             advance nor turns the cutter's edge against the part at the contact, so climb or \
             conventional cannot be set; re-pick the guide chains so the passes run along the band"
        ),
        at,
    )
}

/// Orients a band's pass family (#6288): every pass is read walked as
/// generated and reversed when that sense is not the one `climb`
/// asks for - PER PASS, since a lens band's passes walk opposite ways
/// on either side of its pinch. Answers, per pass, whether it walks
/// FORWARD (place 0 to 1) - the seam ramp's end law reads it. A pass
/// that states no sense is refused by name.
pub(super) fn orient_band(
    ctx: &SenseCtx<'_>,
    band: &mut [Vec<Point3>],
    climb: bool,
    band_no: usize,
) -> Result<Vec<bool>, GenError> {
    let mut forward = Vec::with_capacity(band.len());
    for (e, centers) in band.iter_mut().enumerate() {
        let Some(at) = centers.first().copied() else {
            forward.push(true);
            continue;
        };
        let what = format!("pass {} of band {band_no}", e + 1);
        let got = ctx.climb_as_walked(centers).ok_or_else(|| no_sense(&what, at))?;
        if got != climb {
            centers.reverse();
        }
        forward.push(got == climb);
    }
    Ok(forward)
}

/// Orients the continuous spiral (#6288): reversing the station list
/// also reverses the advance across the band, so the sense stays -
/// the other sense is the spiral of the other hand, wound by
/// `wind(true)`. The spiral is wound with `wind(false)` first and
/// rewound mirrored when its sense is not the one `climb` asks for;
/// either winding that states no sense, or a mirror that still cuts
/// the wrong one, is refused by name.
pub(super) fn orient_spiral<T>(
    ctx: &SenseCtx<'_>,
    climb: bool,
    band_no: usize,
    centers_of: impl Fn(&T) -> &[Point3],
    wind: impl Fn(bool) -> Result<T, GenError>,
) -> Result<T, GenError> {
    let what = format!("the spiral of band {band_no}");
    let read = |out: &T| -> Result<bool, GenError> {
        let c = centers_of(out);
        let at = c.first().copied().unwrap_or(ctx.ax.origin);
        ctx.climb_as_walked(c).ok_or_else(|| no_sense(&what, at))
    };
    let out = wind(false)?;
    if read(&out)? == climb {
        return Ok(out);
    }
    let out = wind(true)?;
    let got = read(&out)?;
    if got != climb {
        let at = centers_of(&out).first().copied().unwrap_or(ctx.ax.origin);
        return Err(GenError::invalid_at(
            format!(
                "Rotary Flow: {what} cuts {} wound either hand - the band cannot be cut {}; use \
                 the Lift link",
                word(got),
                word(climb)
            ),
            at,
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multiaxis::rotary_flow_pass::boxes_of;
    use crate::multiaxis::rotary_flow_unwrap::basis;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    /// A flat strip under the ball: the plane x = 10 about world Z.
    fn strip() -> Vec<Triangle> {
        vec![
            Triangle::new(p3(10.0, -5.0, -5.0), p3(10.0, 5.0, -5.0), p3(10.0, 5.0, 5.0)),
            Triangle::new(p3(10.0, -5.0, -5.0), p3(10.0, 5.0, 5.0), p3(10.0, -5.0, 5.0)),
        ]
    }

    #[test]
    fn the_sense_follows_the_law_and_flips_with_the_walk() {
        let ax = Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) };
        let b = basis(&ax).unwrap();
        let facets = strip();
        let boxes = boxes_of(&facets);
        // The band advances +v; the pass walks +theta (here +y at the
        // +x radial). det[a, u, t] = det[x, z, y] = -1: conventional.
        let ctx = SenseCtx::new(&ax, &b, &facets, &boxes, 1.0, (0.0, 4.0), 4.0);
        let walk = vec![p3(11.0, -1.0, 0.0), p3(11.0, 0.0, 0.0), p3(11.0, 1.0, 0.0)];
        assert_eq!(ctx.climb_as_walked(&walk), Some(false));
        let back: Vec<Point3> = walk.iter().rev().copied().collect();
        assert_eq!(ctx.climb_as_walked(&back), Some(true));
        // The pick order turned round: the band advances -v.
        let ctx = SenseCtx::new(&ax, &b, &facets, &boxes, 1.0, (0.0, -4.0), 4.0);
        assert_eq!(ctx.climb_as_walked(&walk), Some(true));
    }

    #[test]
    fn a_pass_with_no_sense_is_refused_by_name() {
        let ax = Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) };
        let b = basis(&ax).unwrap();
        let facets = strip();
        let boxes = boxes_of(&facets);
        let ctx = SenseCtx::new(&ax, &b, &facets, &boxes, 1.0, (0.0, 4.0), 4.0);
        // The travel runs along the band's own advance and the ball
        // rides on its tip: neither side turns the edge against it.
        let along = vec![p3(11.0, 0.0, -1.0), p3(11.0, 0.0, 0.0), p3(11.0, 0.0, 1.0)];
        assert_eq!(ctx.climb_as_walked(&along), None);
        // No net motion at all.
        let still = vec![p3(11.0, 0.0, 0.0), p3(11.0, 0.0, 0.0)];
        assert_eq!(ctx.climb_as_walked(&still), None);
        let mut band = vec![along];
        let e = orient_band(&ctx, &mut band, true, 2).unwrap_err();
        assert!(format!("{e}").contains("pass 1 of band 2 states no cut sense"), "{e}");
    }

    #[test]
    fn the_spiral_rewinds_the_other_hand_and_refuses_a_hand_that_cannot_turn() {
        let ax = Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) };
        let b = basis(&ax).unwrap();
        let facets = strip();
        let boxes = boxes_of(&facets);
        let ctx = SenseCtx::new(&ax, &b, &facets, &boxes, 1.0, (0.0, 4.0), 4.0);
        let conv = vec![p3(11.0, -1.0, 0.0), p3(11.0, 1.0, 0.1)];
        let climb = vec![p3(11.0, 1.0, 0.0), p3(11.0, -1.0, 0.1)];
        let wind = |mirror: bool| -> Result<Vec<Point3>, GenError> {
            Ok(if mirror { climb.clone() } else { conv.clone() })
        };
        let got = orient_spiral(&ctx, true, 1, |c: &Vec<Point3>| c.as_slice(), wind).unwrap();
        assert_eq!(got, climb);
        let got = orient_spiral(&ctx, false, 1, |c: &Vec<Point3>| c.as_slice(), wind).unwrap();
        assert_eq!(got, conv);
        // A mirror that cuts the same sense is refused, never posted.
        let same = |_: bool| -> Result<Vec<Point3>, GenError> { Ok(conv.clone()) };
        let e = orient_spiral(&ctx, true, 3, |c: &Vec<Point3>| c.as_slice(), same).unwrap_err();
        assert!(format!("{e}").contains("the spiral of band 3 cuts conventional wound either hand"), "{e}");
    }
}
