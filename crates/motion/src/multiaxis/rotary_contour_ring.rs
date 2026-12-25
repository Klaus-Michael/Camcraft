//! One ring of the Rotary Contour ring ladder (#7175, slice 2): the
//! stations of one axial station read round the part, split where the
//! radial ball cannot finish, and each kept stretch chorded by the
//! shared swept-ball walk.
//!
//! A station `(v, theta)` is the radial ball drop onto the real facets
//! (`radial_drop`), pushed out along its radial until every facet
//! keeps the ball radius plus the chord margin
//! (`rotary_flow_pass::ball_center`), the station law of Rotary Guided
//! and of slice 1's wrap passes. A grid station is no station, and the
//! ring is split there, when the drop meets no facet (air), when the
//! ball would cross the rotation axis, or when a face touches the ball
//! at or above its equator about the radial (the Guided contact
//! guard), when the push-out cannot clear within its corridor, or when
//! the stated shank or holder on the radial comes
//! within half a millimetre of the part. Two neighbouring stations whose radii differ by more than
//! the ball radius are split too: a wall across the ring. A grid span
//! whose walk reads a station that is no station, or jumps in radius
//! past the ball radius, is left uncut the same way.
//!
//! Provenance: constant-station (ring) 4-axis finishing with a radial
//! ball from public CAM practice and machine-tool handbooks; composed
//! from this crate's radial drop, push-out, chord walk and contact
//! guard. Our own composition. No vendor material consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_contour_rest::{Left, Rest};
use super::rotary_flow_frame::{cyl_of, station_radial, turn_radius};
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_pass::{PassOut, Walk, ball_center, boxes_of};
use super::rotary_flow_unwrap::{Basis, TAU};
use super::rotary_guided_pass::touch_reach;

/// The kind's name in its refusals and notes.
pub(super) const KIND: &str = "Rotary Contour";

/// The least cosine, from the tool tip about the radial, a contact may
/// stand at: below it the contact is on the ball's equator (Rotary
/// Guided's own contact floor, the sine of 0.06 degrees).
const CONTACT_FLOOR: f64 = 1e-3;

/// The lowest cosine, from the tool tip about the station radial, at
/// which a face within `reach` touches the ball centred at `c` (1 when
/// none does, or the centre has no radial): Rotary Guided's contact
/// read over a ring's own facets.
fn contact_cos(ax: &Axis, basis: &Basis, reach: f64, near: (&[Triangle], &[[f64; 6]]), c: Point3) -> f64 {
    let Some(u) = station_radial(ax, basis, c) else {
        return 1.0;
    };
    let mut worst = 1.0f64;
    for (t, b) in near.0.iter().zip(near.1) {
        if c.x + reach < b[0] || c.x - reach > b[3] || c.y + reach < b[1] || c.y - reach > b[4]
            || c.z + reach < b[2] || c.z - reach > b[5]
        {
            continue;
        }
        let d = closest_pt_tri(c, &[t.a, t.b, t.c]) - c;
        let l = d.dot(d).sqrt();
        if l > 1e-12 && l <= reach {
            worst = worst.min(-(d.x * u[0] + d.y * u[1] + d.z * u[2]) / l);
        }
    }
    worst
}

/// One grid station of a ring.
#[derive(Clone, Copy, Debug)]
pub(super) enum Spot {
    /// The pushed-out ball centre.
    At(Point3),
    /// The drop meets no facet within the ball radius.
    Air,
    /// The ball would cross the rotation axis.
    Thin,
    /// A face touches the ball at or above its equator.
    Side,
    /// The push-out cannot clear the part within its corridor.
    Blocked,
    /// The stated shank or holder on the radial comes within
    /// [`BODY_MARGIN`] of the part.
    Body,
}

/// The clearance the tool body above the ball keeps off the part, mm:
/// the stated shank and holder are cylinders, the real holder's profile
/// is the verify's (it judges the posted program again). A planner
/// stop, not the proof: the kernel reads the body at every station and
/// on every radial lift and plunge, never along a chord's interior or
/// an index over the retract cylinder - the verify's radial field
/// judges those (`ShankHit`, `RapidInStock` and `SweepHit` block the
/// post).
pub(super) const BODY_MARGIN: f64 = 0.5;

/// The tool body above the ball and the whole model it must clear: each
/// cylinder `(from, to, radius)`, mm along the radial from the ball
/// centre, wider than the ball (a narrower one stays inside the clear
/// balls on the radial, the radial drop's own argument). Each is read as
/// the capsule round its axis, a superset of the cylinder.
pub(super) struct Body<'a> {
    pub segs: Vec<(f64, f64, f64)>,
    /// The model's largest vertex radius about the axis: a capsule on
    /// the radial whose inmost point stands past it (plus the margin)
    /// meets no facet.
    pub rho_mesh: f64,
    pub facets: &'a [Triangle],
    pub boxes: &'a [[f64; 6]],
}

impl Body<'_> {
    /// Whether every cylinder at the centre `c` on the radial `u`, and
    /// swept `rise` further out along it, keeps its radius plus the
    /// margin off the part.
    pub(super) fn clear(&self, c: Point3, u: [f64; 3], rho: f64, rise: f64) -> bool {
        let at = |t: f64| Point3::new(c.x + u[0] * t, c.y + u[1] * t, c.z + u[2] * t);
        self.segs.iter().all(|&(a, b, rad)| {
            // The read is a capsule round the cylinder's axis (a superset
            // of the cylinder): its start cap reaches `rad` back inward,
            // and a sweep out along the radial only moves it further out.
            if rho + a - rad > self.rho_mesh + BODY_MARGIN + 1e-6 {
                return true;
            }
            let need = rad + BODY_MARGIN;
            let got = seg_clearance(at(a), at(b + rise.max(0.0)), self.facets, self.boxes, need + 1e-6);
            !got.is_nan() && got >= need
        })
    }

    /// Whether the body stays clear on the radial lift from the ball
    /// centre `c` out to the centre radius `to` (a retract, or the
    /// plunge back in along the same radial). A centre with no radial
    /// is not clear.
    pub(super) fn lifts_clear(&self, ax: &Axis, basis: &Basis, c: Point3, to: f64) -> bool {
        let Some(u) = station_radial(ax, basis, c) else {
            return false;
        };
        let rho = cyl_of(ax, basis, c).2.unwrap_or(0.0);
        self.clear(c, u, rho, to - rho)
    }
}

impl Spot {
    fn words(self) -> &'static str {
        match self {
            Spot::At(_) => "a station",
            Spot::Air => "air",
            Spot::Thin => "ground thinner than the ball (it would cross the rotation axis)",
            Spot::Side => "a face at or above the ball's equator",
            Spot::Body => "the part within reach of the shank or holder",
            Spot::Blocked => "ground the ball cannot clear along its radial",
        }
    }
}

/// The station oracle of one ring: its axial station and the facets a
/// ball on it can touch.
pub(super) struct Ring<'a> {
    pub ax: &'a Axis,
    pub basis: &'a Basis,
    drop: &'a RadialDrop,
    body: &'a Body<'a>,
    pub r: f64,
    pub margin: f64,
    pub v: f64,
    facets: Vec<Triangle>,
    boxes: Vec<[f64; 6]>,
}

impl<'a> Ring<'a> {
    /// The ring at axial station `v` over `facets`: only the facets
    /// within the contact guard's reach along the axis are kept (no
    /// other facet can touch a ball centred in the station's plane).
    #[allow(clippy::too_many_arguments)] // one oracle's flat read
    pub(super) fn new(
        ax: &'a Axis,
        basis: &'a Basis,
        drop: &'a RadialDrop,
        body: &'a Body<'a>,
        facets: &[Triangle],
        r: f64,
        margin: f64,
        v: f64,
    ) -> Self {
        let reach = touch_reach(r, margin) + 1e-6;
        let along = |q: Point3| (q - ax.origin).dot(ax.dir);
        let near: Vec<Triangle> = facets
            .iter()
            .filter(|t| {
                let s = [along(t.a), along(t.b), along(t.c)];
                s[0].min(s[1]).min(s[2]) <= v + reach && s[0].max(s[1]).max(s[2]) >= v - reach
            })
            .copied()
            .collect();
        let boxes = boxes_of(&near);
        Ring { ax, basis, drop, body, r, margin, v, facets: near, boxes }
    }

    /// The station at angle `th`.
    pub(super) fn spot(&self, th: f64) -> Result<Spot, GenError> {
        let Some(touch) = self.drop.centre_radius(self.v, th) else {
            return Ok(Spot::Air);
        };
        if !(touch.is_finite() && turn_radius(self.basis, touch) > self.r) {
            return Ok(Spot::Thin);
        }
        let (ax, b, r, v) = (self.ax, self.basis, self.r, self.v);
        // A push-out that cannot clear within its corridor (a radial that
        // runs along a face, past a slanted end) is no station: a gap,
        // never a made-up centre.
        let Ok(c) = ball_center(ax, b, &self.facets, &self.boxes, th, v, touch, r, self.margin, Some(touch)) else {
            return Ok(Spot::Blocked);
        };
        let near = (&self.facets[..], &self.boxes[..]);
        let below = contact_cos(ax, b, touch_reach(r, self.margin), near, c);
        if below.is_nan() || below < CONTACT_FLOOR {
            return Ok(Spot::Side);
        }
        if let Some(u) = station_radial(ax, b, c)
            && !self.body.clear(c, u, self.rho(c), 0.0)
        {
            return Ok(Spot::Body);
        }
        Ok(Spot::At(c))
    }

    /// The ring's `n` grid stations, `theta_j = 2 pi j / n`.
    pub(super) fn row(&self, n: usize) -> Result<Vec<Spot>, GenError> {
        (0..n).map(|j| self.spot(TAU * j as f64 / n as f64)).collect()
    }

    /// The radial component of a centre about the axis.
    fn rho(&self, c: Point3) -> f64 {
        cyl_of(self.ax, self.basis, c).2.unwrap_or(0.0)
    }

    /// Whether the ring is split between grid stations `a` and `b`
    /// (counted in the rest once per gap, at the station it reads).
    fn split(&self, a: Spot, b: Spot) -> bool {
        match (a, b) {
            (Spot::At(p), Spot::At(q)) => {
                let h = (self.rho(q) - self.rho(p)).abs();
                h.is_nan() || h > self.r
            }
            _ => true,
        }
    }

    /// The ring's kept stretches over `row`, each a list of
    /// `(unwrapped grid index, centre)`, and whether the ring is closed
    /// (no gap: one stretch from the seam round to it again).
    pub(super) fn stretches(&self, row: &[Spot], rest: &mut Rest<'_>) -> (Vec<Vec<(usize, Point3)>>, bool) {
        let n = row.len();
        let ang = |j: f64| TAU * j / n as f64;
        let cut: Vec<bool> = (0..n).map(|j| self.split(row[j], row[(j + 1) % n])).collect();
        for (j, s) in row.iter().enumerate() {
            let held = !cut[j] || !cut[(j + n - 1) % n];
            let why = match s {
                Spot::Air => {
                    rest.air += 1;
                    continue;
                }
                Spot::Thin => Left::Thin,
                Spot::Side => Left::Side,
                Spot::Body => Left::Body,
                Spot::Blocked => Left::Blocked,
                Spot::At(_) if !held => Left::Lone,
                Spot::At(_) => continue,
            };
            rest.add(why, self.v, ang(j as f64));
        }
        for j in (0..n).filter(|&j| cut[j] && matches!((row[j], row[(j + 1) % n]), (Spot::At(_), Spot::At(_)))) {
            rest.add(Left::Wall, self.v, ang(j as f64 + 0.5));
        }
        let Some(j0) = cut.iter().position(|&c| c) else {
            let mut ring: Vec<(usize, Point3)> = Vec::with_capacity(n + 1);
            for (j, s) in row.iter().enumerate() {
                if let Spot::At(c) = s {
                    ring.push((j, *c));
                }
            }
            if let Some(&(_, c0)) = ring.first() {
                ring.push((n, c0));
            }
            return (vec![ring], true);
        };
        let mut out: Vec<Vec<(usize, Point3)>> = Vec::new();
        let mut cur: Vec<(usize, Point3)> = Vec::new();
        for k in 1..=n {
            let j = j0 + k;
            if let Spot::At(c) = row[j % n] {
                cur.push((j, c));
            }
            if cut[j % n] {
                if cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
        (out, false)
    }

    /// One stretch chorded by the shared walk: every kept chord's
    /// midpoint stands within the margin of it and its swept ball keeps
    /// `r + margin / 2` off the part. A grid span whose walk reads a
    /// station that is no station (a gap narrower than the grid), or
    /// whose walked centres jump in radius past the ball radius, is
    /// left uncut: the stretch is split there (counted in the rest) and
    /// nothing is cut across it. Any other refusal stands.
    pub(super) fn walk(&self, n: usize, stretch: &[(usize, Point3)], rest: &mut Rest<'_>) -> Result<Vec<PassOut>, GenError> {
        let ang = |j: usize| TAU * j as f64 / n as f64;
        let missed = std::cell::Cell::new(false);
        let at = |th: f64| -> Result<Point3, GenError> {
            match self.spot(th)? {
                Spot::At(c) => Ok(c),
                s => {
                    missed.set(true);
                    Err(GenError::Invalid(format!("{KIND}: the ring meets {}", s.words())))
                }
            }
        };
        let what = format!("{KIND}: the ring at axial station {:.3} mm", self.v);
        let walk = Walk { at: &at, facets: &self.facets, boxes: &self.boxes, r: self.r, tol: self.margin, what: &what, kind: KIND };
        let mut out: Vec<PassOut> = Vec::new();
        let Some(&(_, first)) = stretch.first() else {
            return Ok(out);
        };
        let mut po = PassOut { centers: vec![first], depth_capped: false };
        for w in stretch.windows(2) {
            let keep = po.centers.len();
            missed.set(false);
            let walked = walk.flatten(ang(w[0].0), w[0].1, ang(w[1].0), w[1].1, 0, &mut po);
            let jumped = walked.is_ok() && po.centers[keep - 1..].windows(2).any(|c| {
                let h = (self.rho(c[1]) - self.rho(c[0])).abs();
                h.is_nan() || h > self.r
            });
            match walked {
                Err(_) if missed.get() => {}
                Err(e) => return Err(e),
                Ok(()) if !jumped => continue,
                Ok(()) => {}
            }
            // The span is left uncut: the stretch so far ends at its
            // start, and a new one begins at its end.
            rest.add(Left::Inner, self.v, 0.5 * (ang(w[0].0) + ang(w[1].0)));
            po.centers.truncate(keep);
            let done = std::mem::replace(&mut po, PassOut { centers: vec![w[1].1], depth_capped: false });
            if done.centers.len() >= 2 {
                out.push(done);
            }
        }
        if po.centers.len() >= 2 {
            out.push(po);
        }
        Ok(out)
    }
}
