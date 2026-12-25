//! The thread mill's grant in the solid law (#1071): a threaded hole's
//! model shows its MINOR cylinder (what CAD draws of a tapped bore), and
//! the helix cuts the thread depth past it, out to the major circle, by
//! design. Material between the two circles is the thread being cut, not
//! part the tool must keep. Specced from the ISO 724 minor/major relation
//! the generator cites (`machining2d::thread_mill`) read against our own
//! solid law ([`super::solid`]).
//!
//! The grant is narrow on purpose. It is the cutting edge's, on a cutting arc
//! (a thread is milled on a helix): the shank, the holder, a rapid and a
//! straight feed get none (#6374). A hit is excused only when BOTH hold:
//! - the facet is the thread's own material: the hole's minor wall
//!   (near-vertical, every vertex on the declared minor circle within
//!   [`WALL_BAND`]), the face the hole opens through (a facet with a
//!   vertex on the minor circle, wholly at or above the hole's entry
//!   height, where the thread breaks out at its mouth), or - for a through
//!   hole - the exit face where it opens out of the bottom (no vertex above
//!   the exit height, and every on-circle vertex at the exit height).
//!   A planar mouth facet can also start between the minor and major
//!   circles; that one is granted only to the cutting edge on a cutting
//!   arc, and only when [`super::thread_opening`] proves it faces up and
//!   is edge-linked to this bore's rim ([`ThreadBore::holds_mouth`]).
//!   For a facet that shares the rim, the NEAREST POINT to the axis must be
//!   on the band as well as the vertices: a chord between two on-circle vertices (a D-bore's
//!   flat, a coarse polygon's side) dips inside the circle by its
//!   sagitta, and is read as a wall only when that dip fits the band
//!   (PR #1099 third review). The wall then stands at that nearest point,
//!   credited at most [`CHORD_CREDIT`] of the dip - tessellation of a
//!   round hole, never a flat. A floor, a wall of another radius, another
//!   hole, or an unproved interruption is never excused. A blind bore can
//!   open into a slot; those faces are proved by the edge links in
//!   [`super::thread_opening`];
//! - the swept cutter piece stays inside the major cylinder OF THE MODEL'S
//!   OWN WALL: the farther tip end's distance from the axis plus the
//!   atom's radius is at most the hit facet's own nearest distance to the
//!   axis plus the thread depth plus the law's allowance (PR #1099
//!   reviews).
//!
//! The band only RECOGNISES the wall; the cap measures the cut. A hole
//! declared wider than the model's, or off its centre, by more than the
//! allowance therefore convicts - the helix would cut that much past the
//! model's real major circle - however small the mismatch, and so do a
//! thread cut past its major circle and a plunge through the hole's floor.
//!
//! One declared exception: a wire thread insert (STI) bore. CAD draws a
//! hole for a helical wire insert at the insert's NOMINAL size (Ø3 for an
//! M3 insert), while the hole the shop cuts is the larger STI tapped hole
//! the insert screws into (its minor and major circles stand about
//! 0.11 x pitch and 0.65 x pitch past the nominal radius - our own reading
//! of the STI basic profile: the tapped hole is the 60-degree thread of
//! diameter D + 2 x 3/4 H). Read against the model's wall, that thread
//! cuts past the wall's own major circle and convicts. When the operation
//! declares the insert ([`ThreadBore::insert`], the nominal radius), a
//! facet recognised on the NOMINAL circle's band - by the same rules as
//! the minor wall - is the insert's prep bore, and the cap is the
//! declared major circle (plus the allowance), not that wall plus the
//! thread depth. A facet not on the nominal band keeps the reading above,
//! and nothing is granted past the declared major circle. The operation
//! layer bounds the declaration (pitch, form, the declared minor inside
//! the STI minor band) before any bore carries it.
//!
//! A tap-drill bore is wider than the minor circle of its thread (6.8 against
//! 6.647 mm for M8x1.25). Where the operation layer knows that bore from the
//! thread callout of the hole (#6374), it states the radius of the bore
//! ([`ThreadBore::wall`]) beside the declared thread. The wall and the rim are
//! then proved on THAT circle, each vertex within [`CHORD_CREDIT`] of it, and
//! the cap is the declared major circle, not the wall plus the thread depth. A
//! statement that the facets do not bear out proves nothing: no other circle
//! is tried, a declared insert's nominal included.

use super::laws::dist2_seg;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// How far a wall vertex may stand off the declared minor circle and
/// still be read as on it, mm, as a share of the radius with a floor:
/// the drill rim law's own band (`rim_is` in the operation layer).
const WALL_BAND_SHARE: f64 = 0.02;
const WALL_BAND: f64 = 0.1;

/// The most of a facet's chord dip read as tessellation of a round wall,
/// mm: the program sim's verdict tolerance, twice the chord the STEP
/// importer meshes at (`CHORD_CAP`), so a full-fidelity round hole is
/// always credited whole and a flat that dips further is graded where
/// it stands, less this.
pub const CHORD_CREDIT: f64 = crate::stock_sim::DEV_TOL;

/// The most a wall facet's unit normal may lean out of the XY plane.
const WALL_NZ: f64 = 0.1;

/// Models can carry a round rim and its planar mouth in separate facets.
const MOUTH_PLANE_TOL: f64 = 1.0e-6;

/// One threaded hole: its axis in XY, the declared minor radius (the
/// model's wall), the major radius the helix is cut to, the height
/// the hole opens at (its entry), and - for a through hole - the height
/// it exits at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadBore {
    pub xy: Point2,
    pub minor: f64,
    pub major: f64,
    pub top: f64,
    pub exit: Option<f64>,
    /// Bottom of the programmed blind thread, for proving a side opening.
    pub opening_floor: Option<f64>,
    /// The radius of the bore that the model has, where a callout states it
    /// (module doc). `None`: the wall is the minor circle.
    pub wall: Option<f64>,
    /// The nominal radius of the wire thread insert the operation
    /// declares (module doc): a wall on this circle is the insert's prep
    /// bore, cut out to the declared `major`. `None` - every thread before
    /// the declaration existed - is the plain minor-wall reading.
    pub insert: Option<f64>,
}

impl ThreadBore {
    pub(super) fn rho(&self, p: Point3) -> f64 {
        (p.x - self.xy.x).hypot(p.y - self.xy.y)
    }

    /// The model's own wall radius about the axis when `t` is the thread's
    /// own material (module doc: the minor wall, or the face the hole opens
    /// through) - the facet's nearest point to the axis in plan, which must
    /// itself be on the minor circle's band, credited at most
    /// [`CHORD_CREDIT`] toward its nearest on-circle vertex - else `None`.
    fn wall_radius(&self, t: &Triangle) -> Option<f64> {
        self.wall_on(t, self.wall.unwrap_or(self.minor))
    }

    /// [`Self::wall_radius`] read against the circle of radius `circle`
    /// about the axis: the minor circle, a stated bore, or a declared
    /// insert's nominal circle ([`Self::reach`]).
    fn wall_on(&self, t: &Triangle, circle: f64) -> Option<f64> {
        let band = (WALL_BAND_SHARE * circle).max(WALL_BAND);
        let on = |r: f64| (r - circle).abs() <= band;
        // A stated bore is known: its vertices stand on it.
        let on_vertex = |r: f64| (r - circle).abs() <= if self.wall.is_some() { CHORD_CREDIT } else { band };
        let plan = self.plan_nearest(t);
        let ons: Vec<f64> = [t.a, t.b, t.c].iter().map(|p| self.rho(*p)).filter(|r| on_vertex(*r)).collect();
        if ons.is_empty() || !on(plan) {
            return None;
        }
        let vertex = ons.iter().copied().fold(f64::INFINITY, f64::min);
        let nearest = plan + (vertex - plan).clamp(0.0, CHORD_CREDIT);
        let ons = ons.len();
        if ons == 3 {
            let (u, v) = (t.b - t.a, t.c - t.a);
            let n = u.cross(v);
            let len = n.dot(n).sqrt();
            if len > f64::EPSILON && (n.z / len).abs() <= WALL_NZ {
                return Some(nearest);
            }
        }
        let at_top = t.a.z.min(t.b.z).min(t.c.z) >= self.top - WALL_BAND;
        let at_exit = self.exit.is_some_and(|exit| self.at_exit(t, exit, on));
        (at_top || at_exit).then_some(nearest)
    }

    /// Whether `t` lies on a through hole's exit face at `exit`: no
    /// vertex rises above the exit plane (within [`WALL_BAND`], so a
    /// blind floor or an intermediate shelf never passes), and every
    /// vertex on the minor circle stands at `exit` (so a lower plate or
    /// feature below the exit never passes, even when the exit face
    /// itself slopes downward away from the hole).
    fn at_exit(&self, t: &Triangle, exit: f64, on: impl Fn(f64) -> bool) -> bool {
        t.a.z.max(t.b.z).max(t.c.z) <= exit + WALL_BAND
            && [t.a, t.b, t.c]
                .into_iter()
                .all(|p| !on(self.rho(p)) || p.z >= exit - WALL_BAND)
    }

    /// The plan distance from the axis to triangle `t`: 0 when the axis
    /// falls inside its plan, else the nearest of its edges (a chord's
    /// middle, not its ends). Non-finite input reads as infinite, which no
    /// band holds.
    pub(super) fn plan_nearest(&self, t: &Triangle) -> f64 {
        let (a, b, c) = (Point2::new(t.a.x, t.a.y), Point2::new(t.b.x, t.b.y), Point2::new(t.c.x, t.c.y));
        let o = self.xy;
        let side = |u: Point2, v: Point2| (v.x - u.x) * (o.y - u.y) - (v.y - u.y) * (o.x - u.x);
        let (d0, d1, d2) = (side(a, b), side(b, c), side(c, a));
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let mixed = (d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0);
        if area != 0.0 && !mixed {
            return 0.0;
        }
        let d2 = dist2_seg(o, a, b).min(dist2_seg(o, b, c)).min(dist2_seg(o, c, a));
        if d2.is_finite() { d2.sqrt() } else { f64::INFINITY }
    }

    /// The wall `t` stands for, as the cap reads it: the radius of the
    /// minor wall the helix's major cylinder grows from
    /// ([`Self::wall_radius`]), or - when the operation declares a wire
    /// thread insert and `t` is recognised on the insert's NOMINAL circle
    /// (module doc) - the declared minor shifted by where the wall stands
    /// in the nominal's band, never past the declared minor: a wall on the
    /// nominal caps at the declared major circle, and a wall drawn inside
    /// the band moves the cap in with it, as the minor-wall reading does.
    /// A stated bore (#6374) is read on its own circle only, the same way:
    /// the declared minor, moved in by as much as the wall stands inside
    /// the stated circle and never out.
    /// `None` when `t` is no wall of this bore.
    fn reach(&self, t: &Triangle) -> Option<f64> {
        if let Some(stated) = self.wall {
            return Some((self.wall_radius(t)? + self.minor - stated).min(self.minor));
        }
        if let Some(nominal) = self.insert.filter(|n| n.is_finite() && *n > 0.0 && *n <= self.minor)
            && let Some(w) = self.wall_on(t, nominal)
        {
            return Some((w + self.minor - nominal).min(self.minor));
        }
        self.wall_radius(t)
    }

    /// Whether a disc of radius `rho` swept between tips `p` and `q`
    /// stays inside the major cylinder of a wall standing at `wall` from
    /// the axis, `allow` granted. The farthest point of a segment from
    /// the axis is one of its ends.
    fn holds(&self, wall: f64, p: Point3, q: Point3, rho: f64, allow: f64) -> bool {
        self.rho(p).max(self.rho(q)) + rho <= wall + (self.major - self.minor) + allow
    }

    pub(super) fn valid(&self) -> bool {
        self.xy.x.is_finite() && self.xy.y.is_finite() && self.minor.is_finite()
            && self.minor > 0.0 && self.major.is_finite() && self.major >= self.minor
            && self.top.is_finite() && self.exit.is_none_or(|e| e.is_finite() && e <= self.top)
            && self.wall.is_none_or(|w| w.is_finite() && w >= self.minor && w < self.major)
            && self.insert.is_none_or(|n| n.is_finite() && n > 0.0 && n <= self.minor)
    }

    pub(super) fn holds_opening(&self, p: Point3, q: Point3, rho: f64, allow: f64) -> bool {
        self.holds(self.minor, p, q, rho, allow)
    }

    /// The circle the model draws this bore's wall on: a stated bore, else
    /// a declared wire insert's nominal (module doc), else the minor circle.
    pub(super) fn wall_circle(&self) -> f64 {
        self.wall.or(self.insert.filter(|n| n.is_finite() && *n > 0.0 && *n <= self.minor)).unwrap_or(self.minor)
    }

    /// The mouth grant (#5260) for a facet the caller has already proved
    /// is a plane the bore opens through and is edge-linked to this bore's
    /// rim ([`super::thread_opening::mouth_facets`]): the facet lies in the
    /// entry plane - or a through bore's exit plane - between the drawn
    /// wall circle ([`Self::wall_circle`]) and the major circle in plan,
    /// and the sweep stays inside the declared major circle. The face can
    /// carry such triangles in the crest's path with no vertex on the rim
    /// (a cosmetic thread circle imprinted on it, say).
    pub(super) fn holds_mouth(&self, t: &Triangle, p: Point3, q: Point3, rho: f64, allow: f64) -> bool {
        let plan = self.plan_nearest(t);
        let in_plane = |z: f64| [t.a, t.b, t.c].iter().all(|v| (v.z - z).abs() <= MOUTH_PLANE_TOL);
        self.valid()
            && plan >= self.wall_circle()
            && plan <= self.major
            && (in_plane(self.top) || self.exit.is_some_and(in_plane))
            && self.holds(self.minor, p, q, rho, allow)
    }
}

/// Whether the hit of an upright cutter disc of radius `rho`, swept
/// between tips `p` and `q`, on facet `t` is a thread being cut.
pub(super) fn excused(bores: &[ThreadBore], t: &Triangle, p: Point3, q: Point3, rho: f64, allow: f64) -> bool {
    bores.iter().any(|b| {
        b.valid() && b.reach(t).is_some_and(|wall| b.holds(wall, p, q, rho, allow))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bore(minor: f64) -> ThreadBore {
        ThreadBore { xy: Point2::new(0.0, 0.0), minor, major: minor + 0.5413, top: 20.0, exit: None, opening_floor: None, wall: None, insert: None }
    }

    /// A vertical wall facet on the chord between plan points `a` and `b`.
    fn wall(a: (f64, f64), b: (f64, f64)) -> Triangle {
        Triangle::new(Point3::new(a.0, a.1, 10.0), Point3::new(b.0, b.1, 10.0), Point3::new(b.0, b.1, 20.0))
    }

    fn on(r: f64, deg: f64) -> (f64, f64) {
        (r * deg.to_radians().cos(), r * deg.to_radians().sin())
    }

    #[test]
    fn a_flat_between_on_circle_corners_is_not_the_wall() {
        // A D-bore's flat from (3, 4) to (-3, 4): 1 mm inside r 5.
        assert_eq!(bore(5.0).wall_radius(&wall((3.0, 4.0), (-3.0, 4.0))), None);
        // An octagon's side on r 5 (4.62 at its middle).
        assert_eq!(bore(5.0).wall_radius(&wall(on(5.0, 0.0), on(5.0, 45.0))), None);
    }

    #[test]
    fn a_tessellated_round_wall_reads_its_circle_and_a_coarse_one_its_chord() {
        // 96 sides on r 15: an 8 um dip, credited whole.
        let fine = bore(15.0).wall_radius(&wall(on(15.0, 0.0), on(15.0, 3.75))).unwrap_or(0.0);
        assert!((fine - 15.0).abs() < 1e-9, "{fine}");
        // 32 sides on r 15: a 72 um dip, still on the band, credited only
        // CHORD_CREDIT - graded near its chord, not at its corners.
        let coarse = bore(15.0).wall_radius(&wall(on(15.0, 0.0), on(15.0, 11.25))).unwrap_or(f64::NAN);
        let chord = 15.0 * (11.25f64 / 2.0).to_radians().cos();
        assert!((coarse - (chord + CHORD_CREDIT)).abs() < 1e-9, "{coarse} vs {chord}");
    }

    #[test]
    fn a_step_reaching_inside_the_mouth_is_not_the_mouth() {
        // A top-level facet with one vertex on r 5 that reaches to r 3.
        let t = Triangle::new(Point3::new(5.0, 0.0, 20.0), Point3::new(3.0, 1.0, 20.0), Point3::new(3.0, -1.0, 20.0));
        assert_eq!(bore(5.0).wall_radius(&t), None);
        // A mouth facet outside the circle still is.
        let m = Triangle::new(Point3::new(5.0, 0.0, 20.0), Point3::new(9.0, 1.0, 20.0), Point3::new(9.0, -1.0, 20.0));
        assert!(bore(5.0).wall_radius(&m).is_some());
    }

    /// #5267 review finding 1: a facet in the entry plane with no rim
    /// vertex is not the bore's own material by its position alone. The
    /// general law refuses it, whatever its facing; only the proved mouth
    /// grant ([`ThreadBore::holds_mouth`]) may pass it, and that grant
    /// keeps the major-circle cap and the entry plane.
    #[test]
    fn a_planar_mouth_facet_without_a_rim_vertex_needs_the_proved_mouth_grant() {
        let b = bore(5.0);
        let up = |z| Triangle::new(
            Point3::new(5.25, -0.1, z), Point3::new(6.0, 0.0, z), Point3::new(5.25, 0.1, z),
        );
        let down = |z| Triangle::new(
            Point3::new(5.25, -0.1, z), Point3::new(5.25, 0.1, z), Point3::new(6.0, 0.0, z),
        );
        let valid = Point3::new(2.5, 0.0, 19.0);
        let oversize = Point3::new(2.6, 0.0, 19.0);
        assert!(!excused(&[b], &up(20.0), valid, valid, 3.0, 0.01));
        assert!(!excused(&[b], &down(20.0), valid, valid, 3.0, 0.01));
        assert!(b.holds_mouth(&up(20.0), valid, valid, 3.0, 0.01));
        assert!(!b.holds_mouth(&up(20.0), oversize, oversize, 3.0, 0.01));
        assert!(!b.holds_mouth(&up(19.5), valid, valid, 3.0, 0.01));
        assert!(!b.holds_mouth(&up(20.5), valid, valid, 3.0, 0.01));
    }

    #[test]
    fn a_through_hole_exit_face_is_excused_while_blind_and_shelves_are_not() {
        let through = ThreadBore { exit: Some(10.0), ..bore(5.0) };
        let exit_facet = |z_rim: f64, z_out: f64| {
            let (a, b) = (on(5.0, 0.0), on(5.0, 3.75));
            Triangle::new(Point3::new(a.0, a.1, z_rim), Point3::new(b.0, b.1, z_rim), Point3::new(9.0, 0.0, z_out))
        };
        let flat_exit = exit_facet(10.0, 10.0);
        // A blind hole has no exit face at z 10.
        assert_eq!(bore(5.0).wall_radius(&flat_exit), None);
        // A through hole excuses its flat exit face, and one sloping away below it.
        assert!(through.wall_radius(&flat_exit).is_some());
        assert!(through.wall_radius(&exit_facet(10.0, 9.0)).is_some());
        // An intermediate shelf between exit and top, or a lower surface below exit, is not excused.
        assert_eq!(through.wall_radius(&exit_facet(15.0, 15.0)), None);
        assert_eq!(through.wall_radius(&exit_facet(9.0, 9.0)), None);
        // A step reaching inside the exit circle is never excused.
        let inner = Triangle::new(Point3::new(5.0, 0.0, 10.0), Point3::new(3.0, 1.0, 10.0), Point3::new(3.0, -1.0, 10.0));
        assert_eq!(through.wall_radius(&inner), None);
        // Inside the major cylinder on the exit face passes; past it convicts.
        let cut = Point3::new(2.5, 0.0, 9.5);
        assert!(excused(&[through], &flat_exit, cut, cut, 3.0, 0.01));
        assert!(!excused(&[through], &flat_exit, Point3::new(2.6, 0.0, 9.5), Point3::new(2.6, 0.0, 9.5), 3.0, 0.01));
        // Non-finite or inverted exit fails closed.
        assert!(!excused(&[ThreadBore { exit: Some(f64::NAN), ..through }], &flat_exit, cut, cut, 3.0, 0.01));
        assert!(!excused(&[ThreadBore { exit: Some(21.0), ..through }], &flat_exit, cut, cut, 3.0, 0.01));
    }
}

#[cfg(test)]
#[path = "thread_bore_wall_tests.rs"]
mod wall_tests;

#[cfg(test)]
#[path = "thread_bore_insert_tests.rs"]
mod insert_tests;
