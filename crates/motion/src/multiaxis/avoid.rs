//! Collision-aware orientation (M5.1 stage F): the spindle dodges the
//! part WITHOUT moving the ball. The whole kind rides law (f) - a
//! sphere's envelope is rotation-invariant about its center - so the
//! axis at a ball centre is free while the cut it makes is fixed (the
//! posted tip follows the pose, `c - r·a`, the pivot law): leaning
//! the spindle cannot gouge a micron the vertical pose did not already
//! own. What stage F adds to stage C's pose law is the second opinion:
//! where the commanded pose would drive the SHANK into material, the
//! spindle tilts to the nearest clear angle inside the max-tilt cone,
//! and where no angle inside the cone clears, the path refuses by name
//! instead of shipping a warning post-time would have to catch.
//!
//! The conservative collision test mirrors `camcraft_sim::verify`'s
//! law (c): each shank band is enclosed in a
//! vertical column - shifted to the band's mid-height point on the
//! leaning axis, widened by the band's half-length spread, bottomed at
//! the lower axis end minus the band radius. The inner disc is
//! excluded from that conservative annulus test. It is not proof of
//! a cut above the flute: a second test checks the actual finite
//! bands in tool coordinates, including inside that disc. Both tests
//! read continuous facets. The verifier still judges poses at post time.
//!
//! Provenance: tool-axis tilt optimization against shank collision is
//! published 5-axis practice (the sphere-envelope freedom is the
//! geometric reason it is exact); the enclosure is this codebase's
//! own law (c) - including its upright case, where the column floor
//! stands AT the band's lower end (the floor being cut is the
//! flute's kerf, never a graze) and the discount appears only for a
//! leaning band, whose swept rim dips below the axis-plane end. No
//! vendor material consulted.

use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::{Point3, Triangle};

use super::axis_point::frame;
use super::facet_clip::{Plane, intersection};

/// Kerf margin for the legacy conservative annulus.
const EXC: f64 = 1e-6;
const BAND_EPS: f64 = 1e-9;

/// The upright test, as strict as the `camcraft_cl::is_vertical` the
/// verifier branches on: a pose stated as exactly vertical keeps its
/// band's floor at the band's own bottom end.
const VERT_EPS: f64 = 1e-12;

/// The tool above the ball, in the stack `verify`'s law (c) reads:
/// a shank standing on the flute, a holder on the shank. Lengths
/// stack upward from the tool tip along its axis. The radii are those
/// of the physical shank and holder bands.
#[derive(Clone, Copy, Debug)]
pub struct Shank {
    pub flute_len: f64,
    pub shank_r: f64,
    pub shank_len: f64,
    pub holder_r: f64,
    pub holder_len: f64,
}

impl Shank {
    /// The two physical bands as `(axial offset from tip, radius, length)`.
    fn bands(&self) -> [(f64, f64, f64); 2] {
        [
            (self.flute_len, self.shank_r, self.shank_len),
            (self.flute_len + self.shank_len, self.holder_r, self.holder_len),
        ]
    }
}

/// Does the shank of the ball CENTRED at `c` posing `a` touch
/// material? The pivot law ([`super::retip`]): the tool turns about
/// the ball's centre, so the band stack - which law (c) measures up
/// from the TIP - stands on the tip `c - r·a` this pose puts the
/// stream at. Every pose-search caller asks through here.
pub(crate) fn shank_hits_at(
    c: Point3,
    a: [f64; 3],
    r: f64,
    s: &Shank,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
) -> bool {
    bands_hit_at(c, a, r, s.flute_len, &s.bands(), facets, boxes)
}

/// [`shank_hits_at`] for any stack of bands `(axial offset from tip,
/// radius, length)` above flutes `flute_len` long (#5637: a holder
/// outline's own bands). The same test, band by band.
pub(crate) fn bands_hit_at(
    c: Point3,
    a: [f64; 3],
    r: f64,
    flute_len: f64,
    bands: &[(f64, f64, f64)],
    facets: &[Triangle],
    boxes: &[[f64; 6]],
) -> bool {
    bands_hit(super::retip::tip_of(c, Some(a), r), a, r, flute_len, bands, facets, boxes)
}

/// Does the flute above the ball's equator cut into the part when the
/// ball centred at `c` poses `a`? The upright plan owns that band only
/// while the tool stands upright: a lean swings it about the centre,
/// and a lean toward a wall the ball touches drives it into the wall.
/// The band is the cylinder from the centre to the flute's top, `inset`
/// thinner than the ball, so a wall the ball is planned to touch reads
/// as touched only past that much. Facets come with their AABB shells.
pub(crate) fn flute_hits_at(
    c: Point3,
    a: [f64; 3],
    r: f64,
    flute_len: f64,
    inset: f64,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
) -> bool {
    let br = r - inset;
    if !(flute_len > r && br > 0.0) {
        return false; // The ball is the whole flute.
    }
    let axis = Point3::new(a[0], a[1], a[2]);
    let Some((u, v)) = frame(axis) else {
        return true; // Cannot prove clearance without a tool frame.
    };
    let p = super::retip::tip_of(c, Some(a), r);
    let local = |q: Point3| {
        let d = q - p;
        Point3::new(d.dot(u), d.dot(v), d.dot(axis))
    };
    let half = 0.5 * (flute_len - r);
    let m = super::retip::along(p, a, r + half);
    let reach = half.hypot(br) + BAND_EPS;
    let planes = [
        Plane {
            n: Point3::new(0.0, 0.0, -1.0),
            d: -r,
        },
        Plane {
            n: Point3::new(0.0, 0.0, 1.0),
            d: flute_len,
        },
    ];
    facets.iter().zip(boxes).any(|(f, bx)| {
        let dx = (bx[0] - m.x).max(m.x - bx[3]).max(0.0);
        let dy = (bx[1] - m.y).max(m.y - bx[4]).max(0.0);
        let dz = (bx[2] - m.z).max(m.z - bx[5]).max(0.0);
        dx * dx + dy * dy + dz * dz <= reach * reach
            && band_hits_face(&Triangle::new(local(f.a), local(f.b), local(f.c)), r, br, &planes)
    })
}

/// Does the shank at tip `p` posing `a` (unit, tip-to-spindle) touch
/// material? Facets come with their AABB shells; the box gate carries
/// both bands' worst-case reach, so the exact test only runs where a
/// box says the column could even stand.
fn bands_hit(
    p: Point3,
    a: [f64; 3],
    r: f64,
    flute_len: f64,
    bands: &[(f64, f64, f64)],
    facets: &[Triangle],
    boxes: &[[f64; 6]],
) -> bool {
    let axis = Point3::new(a[0], a[1], a[2]);
    let Some((u, v)) = frame(axis) else {
        return true; // Cannot prove clearance without a tool frame.
    };
    let axy = f64::hypot(a[0], a[1]);
    let local = |q: Point3| {
        let d = q - p;
        Point3::new(d.dot(u), d.dot(v), d.dot(axis))
    };
    for &(above, br, bl) in bands {
        if br <= 0.0 || bl <= 0.0 {
            continue;
        }
        let top = above + bl;
        if ![above, br, top].into_iter().all(f64::is_finite) {
            return true;
        }
        let mid = above + bl * 0.5;
        let reach = br + bl * 0.5 * axy + BAND_EPS;
        let (cx, cy) = (p.x + mid * a[0], p.y + mid * a[1]);
        let check_annulus = br > r + EXC;
        // The column floor mirrors law (c) exactly: an upright band
        // starts AT its lower end - the floor being cut stands below
        // that plane and is the flute's own kerf, never a graze - and
        // only a LEANING band pays the disc-radius discount, because
        // only its swept rim dips below the axis-plane end.
        let (z0, z1) = (p.z + above * a[2], p.z + top * a[2]);
        let h0 = z0.min(z1) - if axy <= VERT_EPS { 0.0 } else { br };
        let band_floor = z0.min(z1) - br * axy;
        let h1 = z0.max(z1) + br + BAND_EPS;
        let bottom = (above - BAND_EPS).max(flute_len);
        let axial_planes = [
            Plane {
                n: Point3::new(0.0, 0.0, -1.0),
                d: -bottom,
            },
            Plane {
                n: Point3::new(0.0, 0.0, 1.0),
                d: top + BAND_EPS,
            },
        ];
        for (f, bx) in facets.iter().zip(boxes) {
            if bx[3] < cx - reach
                || bx[0] > cx + reach
                || bx[4] < cy - reach
                || bx[1] > cy + reach
            {
                continue;
            }
            // Keep law (c)'s strict floor and width filter for the annulus.
            if check_annulus && bx[5] > h0 && face_in_column(f, cx, cy, reach, r + EXC) {
                return true;
            }
            if bx[5] < band_floor - BAND_EPS || bx[2] > h1 {
                continue;
            }
            let f = Triangle::new(local(f.a), local(f.b), local(f.c));
            if band_hits_face(&f, flute_len, br + BAND_EPS, &axial_planes) {
                return true;
            }
        }
    }
    false
}

/// Above the flute a facet can hit even a band narrower than the cutter.
/// Clip before projecting: the portion below the band's floor (the
/// flute's top for the shank, the ball's centre for the flute) must not
/// supply the radial overlap for an otherwise clear crossing face.
fn band_hits_face(f: &Triangle, floor: f64, radius: f64, planes: &[Plane; 2]) -> bool {
    if [f.a, f.b, f.c].into_iter().all(|q| q.is_finite() && q.z <= floor) {
        return false; // Includes a face on the flute's end plane.
    }
    let Some(poly) = intersection(f, planes) else {
        return true;
    };
    // In the radial plane the convex polygon meets the disc if an edge
    // reaches it or the polygon encloses its centre. A collapsed projection
    // is handled by the edge distances alone.
    let origin = Point2::new(0.0, 0.0);
    let (mut positive, mut negative) = (false, false);
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let distance = point_segment_distance(origin, Point2::new(p.x, p.y), Point2::new(q.x, q.y));
        let side = p.x * q.y - p.y * q.x;
        if !distance.is_finite() || !side.is_finite() || distance <= radius {
            return true;
        }
        positive |= side > 0.0;
        negative |= side < 0.0;
    }
    positive != negative
}

/// The continuous form of the column test on one triangle: some point
/// of it stands at column distance AND outside the kerf AND at or
/// above the column floor. The floor rides the box gate (a box fully
/// below h0 never reaches here); the XY part is exact because distance
/// to a fixed point is convex - its image over the triangle is the
/// interval `[dmin, dmax]` with `dmax` at a vertex - and a band always
/// reaches past the kerf (`reach > r + EXC`, the band filter).
fn face_in_column(f: &Triangle, cx: f64, cy: f64, reach: f64, kerf: f64) -> bool {
    let (da, db, dc) = (dxy(f.a, cx, cy), dxy(f.b, cx, cy), dxy(f.c, cx, cy));
    if da.max(db.max(dc)) <= kerf {
        return false; // outside the scope of the annulus test
    }
    dist_tri_2d(cx, cy, da, db, dc, f) <= reach
}

/// XY distance from a point to a triangle's projection.
fn dist_tri_2d(cx: f64, cy: f64, da: f64, db: f64, dc: f64, f: &Triangle) -> f64 {
    if da == 0.0 || db == 0.0 || dc == 0.0 || inside_2d(cx, cy, f) {
        return 0.0;
    }
    seg_dist(cx, cy, f.a, f.b)
        .min(seg_dist(cx, cy, f.b, f.c))
        .min(seg_dist(cx, cy, f.c, f.a))
        .min(da.min(db.min(dc)))
}

fn dxy(q: Point3, cx: f64, cy: f64) -> f64 {
    f64::hypot(q.x - cx, q.y - cy)
}

/// Same-side-of-all-edges test, in XY only.
fn inside_2d(cx: f64, cy: f64, f: &Triangle) -> bool {
    let cr = |a: Point3, b: Point3| (b.x - a.x) * (cy - a.y) - (b.y - a.y) * (cx - a.x);
    let (r1, r2, r3) = (
        cr(f.a, f.b),
        cr(f.b, f.c),
        cr(f.c, f.a),
    );
    (r1 >= 0.0 && r2 >= 0.0 && r3 >= 0.0) || (r1 <= 0.0 && r2 <= 0.0 && r3 <= 0.0)
}

fn seg_dist(cx: f64, cy: f64, a: Point3, b: Point3) -> f64 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let ee = ex * ex + ey * ey;
    let t = if ee > 0.0 {
        (((cx - a.x) * ex + (cy - a.y) * ey) / ee).clamp(0.0, 1.0)
    } else {
        0.0
    };
    f64::hypot(cx - a.x - t * ex, cy - a.y - t * ey)
}

/// The angle between two unit directions, degrees.
fn ang(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    d.acos().to_degrees()
}

/// Tilt off `n` within the cone until the shank clears, choosing the
/// pose that rotates the spindle least from the `prev` one (the
/// shortest-travel law: between two cuts the A/C head moves as little
/// as any clear pose allows - which is also what keeps an escape from
/// oscillating between neighboring moves). The cone is the one
/// `command_axis` clamps into: half-angle around the contact normal.
/// Returns `None` when nothing inside the cone clears - the caller
/// refuses by name, never posts a path whose shank is already known
/// to touch. `c` is the BALL CENTRE: every candidate turns about it
/// and stands its bands on its own tip (the pivot law).
#[allow(clippy::too_many_arguments)] // flat geometry args, like shank_hits
pub(crate) fn escape_axis(
    c: Point3,
    a0: [f64; 3],
    n: Point3,
    prev: [f64; 3],
    cone_deg: f64,
    r: f64,
    s: &Shank,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
) -> Option<[f64; 3]> {
    // Orthonormal frame around the cone's axis n.
    let dn = a0[0] * n.x + a0[1] * n.y + a0[2] * n.z;
    let mut u = Point3::new(a0[0] - n.x * dn, a0[1] - n.y * dn, a0[2] - n.z * dn);
    let ul = u.dot(u).sqrt();
    if ul <= 1e-12 {
        // The pose stands ON the normal: its azimuth is whatever
        // leaves a horizontal frame - z's answer first, x's when n is z.
        u = if n.z.abs() < 0.999 {
            let w = Point3::new(0.0, 0.0, 1.0);
            let c = w.cross(n);
            let cl = c.dot(c).sqrt();
            Point3::new(c.x / cl, c.y / cl, c.z / cl)
        } else {
            Point3::new(1.0, 0.0, 0.0)
        };
    } else {
        u = Point3::new(u.x / ul, u.y / ul, u.z / ul);
    }
    let v = n.cross(u);
    let th0 = ang(a0, [n.x, n.y, n.z]);
    let cap = cone_deg.max(th0).min(85.0);
    // The candidate net: the tilt grid spans the cone's edge and the
    // nominal's own latitude; the azimuths are eight spokes, so an
    // away-from-the-collision direction is never more than 22.5 deg
    // from one. Nominal itself is not a candidate - it is what hit.
    let mut cands: Vec<([f64; 3], f64, f64)> = Vec::new();
    let thetas = [0.0, cap, cap * 0.5, cap * 0.25, cap * 0.75, th0, cap / 3.0, cap * 2.0 / 3.0];
    for th in thetas {
        let (ct, st) = (th.to_radians().cos(), th.to_radians().sin());
        for m in 0..8 {
            let ph = m as f64 * 45.0f64.to_radians();
            let (cp, sp) = (ph.cos(), ph.sin());
            let a = [
                n.x * ct + st * (u.x * cp + v.x * sp),
                n.y * ct + st * (u.y * cp + v.y * sp),
                n.z * ct + st * (u.z * cp + v.z * sp),
            ];
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            let a = [a[0] / l, a[1] / l, a[2] / l];
            if ang(a, a0) <= 1e-6 || ang(a, [n.x, n.y, n.z]) > cap + 1e-6 {
                continue;
            }
            cands.push((a, ang(a, prev), ang(a, a0)));
        }
    }
    // Shortest axis travel first; the nominal's own lean breaks ties.
    cands.sort_by(|x, y| x.1.total_cmp(&y.1).then(x.2.total_cmp(&y.2)));
    cands.dedup_by(|x, y| ang(x.0, y.0) <= 1e-9);
    cands
        .into_iter()
        .map(|(a, _, _)| a)
        .find(|&a| !shank_hits_at(c, a, r, s, facets, boxes))
}
