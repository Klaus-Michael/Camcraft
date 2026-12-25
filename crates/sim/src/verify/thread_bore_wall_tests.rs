//! #6374: a stated tap-drill bore under a declared thread (M8x1.25: minor
//! 3.3234, bore 3.4, major 4.0). The rim and the wall are proved on the bore,
//! the cut is held to the declared major circle, and each bore that is not the
//! stated one stays refused.
//!
//! Provenance: our own synthetic plates over our own law; ISO 724 sizes.

use super::super::probe::Cutter;
use super::super::solid::{SolidLaw, solid_hits_threaded};
use super::super::types::{ToolGeom, Warning};
use super::*;
use crate::cl::{Move, MoveKind, Toolpath};

const MINOR: f64 = 3.323_437_5;
const MAJOR: f64 = 4.0;
const WALL: f64 = 3.4;
/// A ring in the top face between the bore and the major circle.
const RING: f64 = 3.7;
const TOP: f64 = 10.0;
const SIDES: usize = 96;
const MILL: f64 = 2.0;
/// A shank and a holder that clear the bore on the orbit of the thread: 2.0 + 1.3 under 3.4.
const SLIM: f64 = 1.3;

fn thread() -> ThreadBore {
    ThreadBore { xy: Point2::new(0.0, 0.0), minor: MINOR, major: MAJOR, top: TOP, exit: Some(0.0), opening_floor: None, wall: Some(WALL), insert: None }
}

struct Plate(Vec<Triangle>);

impl Plate {
    fn tri(&mut self, a: Point3, b: Point3, c: Point3, want: Point3) {
        let n = (b - a).cross(c - a);
        if n.dot(n) < 1e-18 {
            return; // a ring that ends on the axis
        }
        self.0.push(if n.dot(want) >= 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    }

    /// A ring of facets between two circles (radius, height) about the axis.
    fn band(&mut self, (r0, z0): (f64, f64), (r1, z1): (f64, f64), want: impl Fn(f64) -> Point3) {
        for k in 0..SIDES {
            let at = |r: f64, k: usize, z: f64| {
                let a = std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64;
                Point3::new(r * a.cos(), r * a.sin(), z)
            };
            let w = want(std::f64::consts::TAU * (k as f64 + 0.5) / SIDES as f64);
            self.tri(at(r0, k, z0), at(r0, k + 1, z0), at(r1, k + 1, z1), w);
            self.tri(at(r0, k, z0), at(r1, k + 1, z1), at(r1, k, z1), w);
        }
    }
}

const UP: Point3 = Point3 { x: 0.0, y: 0.0, z: 1.0 };
const DOWN: Point3 = Point3 { x: 0.0, y: 0.0, z: -1.0 };

/// A round plate of radius 15, 10 thick, with a hole down `profile` ((r, z)
/// from the mouth to the exit). The top face is meshed through [`RING`].
fn plate(profile: &[(f64, f64)]) -> Vec<Triangle> {
    plate_through(profile, RING)
}

fn plate_through(profile: &[(f64, f64)], ring: f64) -> Vec<Triangle> {
    let mut p = Plate(Vec::new());
    let (mouth, exit) = (profile[0], profile[profile.len() - 1]);
    p.band(mouth, (ring, TOP), |_| UP);
    p.band((ring, TOP), (15.0, TOP), |_| UP);
    for w in profile.windows(2) {
        let flat = w[0].1 == w[1].1;
        let facing = if w[1].0 < w[0].0 { UP } else { DOWN };
        p.band(w[0], w[1], |a| if flat { facing } else { Point3::new(-a.cos(), -a.sin(), 0.0) });
    }
    p.band((15.0, TOP), (15.0, 0.0), |a| Point3::new(a.cos(), a.sin(), 0.0));
    // A hole that ends on its axis is blind: the underside is whole.
    p.band((exit.0, 0.0), (15.0, 0.0), |_| DOWN);
    p.0
}

fn hole(r: f64) -> Vec<Triangle> {
    plate(&[(r, TOP), (r, 0.0)])
}

/// What the solid law says of a move of the mill, whose edge stands `flute`
/// over the tip, then a shank and a holder of the given radii.
fn law(faces: &[Triangle], bore: ThreadBore, m: Move, flute: f64, shank: f64, holder: f64) -> Vec<Warning> {
    let geom = ToolGeom { radius: MILL, nose_radius: 0.0, flute_len: flute, shank_radius: shank, shank_len: 4.0, holder_radius: holder, holder_len: 20.0 };
    let path = Toolpath { moves: vec![m], ..Toolpath::default() };
    solid_hits_threaded(&path, faces, &Cutter::flat(&geom), &SolidLaw { step: 0.25, allow: 0.01, hole_walls: false }, &[], &[bore])
}

/// A quarter helix whose teeth reach `reach` from the axis, its tip from `z`.
fn helix(reach: f64, z: f64) -> Move {
    let r = reach - MILL;
    Move::new(MoveKind::Feed, Point3::new(r, 0.0, z), Point3::new(0.0, r, z + 0.3125), Some(300.0)).with_arc(Point2::new(0.0, 0.0), true)
}

/// The helix of the thread through the mouth.
fn cut(faces: &[Triangle], bore: ThreadBore) -> Vec<Warning> {
    law(faces, bore, helix(MAJOR, 5.0), 6.0, SLIM, SLIM)
}

#[test]
fn the_thread_of_a_stated_bore_passes_its_wall_and_its_mouth() {
    assert_eq!(cut(&hole(WALL), thread()), Vec::new());
    // Not stated, the rim is looked for on the minor circle and the mouth is not proved.
    assert!(!cut(&hole(WALL), ThreadBore { wall: None, ..thread() }).is_empty());
    // The thread on a bore at its own minor circle is read as before.
    assert_eq!(cut(&hole(MINOR), ThreadBore { wall: None, ..thread() }), Vec::new());
}

#[test]
fn the_cut_is_held_to_the_declared_major_circle_not_to_the_bore_and_the_depth() {
    let faces = hole(WALL);
    // The wall plus the thread depth is 4.0766: inside it, past the major circle.
    for reach in [MAJOR + 0.02, WALL + MAJOR - MINOR] {
        assert!(!law(&faces, thread(), helix(reach, 5.0), 6.0, SLIM, SLIM).is_empty(), "through the mouth: {reach}");
        assert!(!law(&faces, thread(), helix(reach, 3.0), 4.0, SLIM, SLIM).is_empty(), "in the wall: {reach}");
    }
    assert_eq!(law(&faces, thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM), Vec::new(), "in the wall");
}

#[test]
fn a_bore_that_is_not_the_stated_one_is_refused() {
    // Narrower and wider than stated, each side of the 0.01 mm that a vertex may stand off.
    for r in [WALL - 0.02, WALL + 0.02, MINOR] {
        assert!(!cut(&hole(r), thread()).is_empty(), "a bore at {r}");
        assert!(!law(&hole(r), thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM).is_empty(), "the wall at {r}");
    }
}

#[test]
fn a_coarse_wall_moves_the_cap_in_by_its_dip() {
    // One side of 24 on the bore dips 0.029 mm inside it; 0.01 mm of that is tessellation.
    let a = std::f64::consts::TAU / 24.0;
    let p = |k: f64, z: f64| Point3::new(WALL * (a * k).cos(), WALL * (a * k).sin(), z);
    let side = Triangle::new(p(0.0, 2.0), p(1.0, 2.0), p(1.0, 8.0));
    let dip = WALL * (1.0 - (a / 2.0).cos());
    let at = thread().reach(&side).unwrap_or(f64::NAN);
    assert!((at - (MINOR - dip + CHORD_CREDIT)).abs() < 1e-9, "{at}");
    let tip = |reach: f64| Point3::new(reach - MILL, 0.0, 3.0);
    let cap = MAJOR - dip + CHORD_CREDIT + 0.01;
    assert!(excused(&[thread()], &side, tip(cap - 1e-6), tip(cap - 1e-6), MILL, 0.01));
    assert!(!excused(&[thread()], &side, tip(cap + 1e-6), tip(cap + 1e-6), MILL, 0.01));
}

#[test]
fn a_wall_outside_the_stated_bore_does_not_move_the_cap_out() {
    // A bore that is drawn 0.008 mm wider than stated is that bore still: a vertex may stand 0.01 mm off.
    let (a, r) = (std::f64::consts::TAU / SIDES as f64, WALL + 0.8 * CHORD_CREDIT);
    let p = |k: f64, z: f64| Point3::new(r * (a * k).cos(), r * (a * k).sin(), z);
    let side = Triangle::new(p(0.0, 2.0), p(1.0, 2.0), p(1.0, 8.0));
    assert_eq!(thread().reach(&side), Some(MINOR), "the cap grows from the declared minor circle");
    let tip = |reach: f64| Point3::new(reach - MILL, 0.0, 3.0);
    let cap = MAJOR + 0.01;
    assert!(excused(&[thread()], &side, tip(cap - 1e-6), tip(cap - 1e-6), MILL, 0.01));
    assert!(!excused(&[thread()], &side, tip(cap + 1e-6), tip(cap + 1e-6), MILL, 0.01), "a wider wall gives no wider thread");
}

#[test]
fn a_facet_inside_the_stated_bore_is_not_its_mouth() {
    // In the entry plane, a facet that starts 3.36 mm from the axis stands inside the 3.4 mm bore.
    let up = |r: f64| Triangle::new(Point3::new(r, -0.2, TOP), Point3::new(r, 0.2, TOP), Point3::new(3.9, 0.0, TOP));
    let tip = Point3::new(MAJOR - MILL, 0.0, 5.0);
    assert!(thread().holds_mouth(&up(WALL + 0.01), tip, tip, MILL, 0.01), "between the bore and the major circle");
    assert!(!thread().holds_mouth(&up(3.36), tip, tip, MILL, 0.01), "inside the stated bore");
    assert!(ThreadBore { wall: None, ..thread() }.holds_mouth(&up(3.36), tip, tip, MILL, 0.01), "not stated: from the minor circle");
}

#[test]
fn a_stated_bore_is_read_before_the_nominal_of_a_wire_insert() {
    // Both on one hole: only the stated circle is the wall, and the mouth starts on it.
    let (a, nominal) = (std::f64::consts::TAU / SIDES as f64, 3.25);
    let side = |r: f64| Triangle::new(Point3::new(r, 0.0, 2.0), Point3::new(r * a.cos(), r * a.sin(), 2.0), Point3::new(r * a.cos(), r * a.sin(), 8.0));
    let both = ThreadBore { insert: Some(nominal), ..thread() };
    let insert = ThreadBore { wall: None, ..both };
    let minor = |r: Option<f64>| r.is_some_and(|r| (r - MINOR).abs() < 1e-9);
    assert!(both.valid() && insert.valid());
    assert_eq!(both.reach(&side(nominal)), None, "a wall on the nominal is not the stated bore");
    assert!(minor(insert.reach(&side(nominal))), "not stated: the insert reads its nominal");
    assert!(minor(both.reach(&side(WALL))), "the stated bore");
    let lip = Triangle::new(Point3::new(3.3, -0.2, TOP), Point3::new(3.3, 0.2, TOP), Point3::new(3.9, 0.0, TOP));
    let tip = Point3::new(MAJOR - MILL, 0.0, 5.0);
    assert!(!both.holds_mouth(&lip, tip, tip, MILL, 0.01), "inside the stated bore");
    assert!(insert.holds_mouth(&lip, tip, tip, MILL, 0.01), "not stated: from the nominal");
}

#[test]
fn a_thread_too_wide_for_the_bore_or_off_its_centre_is_refused() {
    let wide = ThreadBore { minor: 3.45, major: 3.45 + MAJOR - MINOR, ..thread() };
    assert!(!wide.valid(), "a bore inside the minor circle of its thread");
    for wall in [Some(WALL), None] {
        let b = ThreadBore { wall, ..wide };
        assert!(!law(&hole(WALL), b, helix(b.major, 5.0), 6.0, SLIM, SLIM).is_empty(), "{wall:?}");
    }
    for bad in [MAJOR, f64::NAN, f64::INFINITY, 0.0] {
        assert!(!ThreadBore { wall: Some(bad), ..thread() }.valid(), "{bad}");
    }
    let off: Vec<Triangle> = hole(WALL).iter().map(|t| {
        let p = |q: Point3| Point3::new(q.x + 0.03, q.y, q.z);
        Triangle::new(p(t.a), p(t.b), p(t.c))
    }).collect();
    assert!(!cut(&off, thread()).is_empty());
}

#[test]
fn the_wall_of_another_hole_inside_the_major_circle_is_refused() {
    let mut faces = hole(WALL);
    let clean = law(&faces, thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM);
    assert_eq!(clean, Vec::new());
    // A neighbour's wall, 3.7 from the axis, in the path of the teeth.
    let p = Point3::new;
    faces.push(Triangle::new(p(2.7, 2.5, 2.0), p(2.5, 2.7, 2.0), p(2.6, 2.65, 9.0)));
    assert!(!law(&faces, thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM).is_empty());
}

#[test]
fn a_blind_floor_and_a_shelf_are_refused() {
    // The bore stops at z 4 over a closed floor; the teeth go to z 3.
    let floor = plate(&[(WALL, TOP), (WALL, 4.0), (0.0, 4.0)]);
    assert!(!law(&floor, thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM).is_empty());
    // A shelf that narrows the bore to 3 mm below z 5.
    let shelf = plate(&[(WALL, TOP), (WALL, 5.0), (3.0, 5.0), (3.0, 0.0)]);
    assert!(!law(&shelf, thread(), helix(MAJOR, 4.0), 4.0, SLIM, SLIM).is_empty());
    assert_eq!(law(&shelf, thread(), helix(MAJOR, 5.5), 4.0, SLIM, SLIM), Vec::new(), "above the shelf it is the thread");
}

#[test]
fn the_shank_the_holder_and_a_rapid_on_the_mouth_are_refused() {
    let faces = hole(WALL);
    let shank = law(&faces, thread(), helix(MAJOR, 8.0), 1.0, MILL, SLIM);
    assert!(shank.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{shank:?}");
    let holder = law(&faces, thread(), helix(MAJOR, 4.5), 1.0, SLIM, MILL);
    assert!(holder.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{holder:?}");
    let r = MAJOR - MILL;
    let rapid = Move::new(MoveKind::Rapid, Point3::new(r, 0.0, 5.0), Point3::new(r, 0.0, 5.3), None);
    assert!(!law(&faces, thread(), rapid, 6.0, SLIM, SLIM).is_empty());
    let straight = Move::new(MoveKind::Feed, Point3::new(r, 0.0, 5.0), Point3::new(r, 0.0, 5.3), Some(300.0));
    assert!(!law(&faces, thread(), straight, 6.0, SLIM, SLIM).is_empty());
}

/// Below the mouth the wall is the only facet in reach: the grant of the wall
/// is the cutting edge's on the helix too.
#[test]
fn the_shank_the_holder_a_rapid_and_a_straight_feed_in_the_wall_are_refused() {
    let faces = hole(WALL);
    let struck = |w: &[Warning]| w.iter().any(|w| matches!(w, Warning::ShankHit { part: true, .. }));
    // The tip at z 1 with a 1 mm edge: the shank stands from z 2 to 6, the holder over it to z 10.3 at most.
    let low = |shank: f64, holder: f64, len: f64| {
        let geom = ToolGeom { radius: MILL, nose_radius: 0.0, flute_len: 1.0, shank_radius: shank, shank_len: 4.0, holder_radius: holder, holder_len: len };
        let path = Toolpath { moves: vec![helix(MAJOR, 1.0)], ..Toolpath::default() };
        solid_hits_threaded(&path, &faces, &Cutter::flat(&geom), &SolidLaw { step: 0.25, allow: 0.01, hole_walls: false }, &[], &[thread()])
    };
    assert_eq!(low(SLIM, SLIM, 2.0), Vec::new(), "both clear the bore");
    assert!(struck(&low(1.45, SLIM, 2.0)), "a shank 0.05 mm in the wall: {:?}", low(1.45, SLIM, 2.0));
    assert!(struck(&low(SLIM, 1.45, 2.0)), "a holder 0.05 mm in the wall: {:?}", low(SLIM, 1.45, 2.0));
    let r = MAJOR - MILL;
    let to = |kind, feed| Move::new(kind, Point3::new(r, 0.0, 3.0), Point3::new(r, 0.0, 3.3), feed);
    assert_eq!(law(&faces, thread(), helix(MAJOR, 3.0), 4.0, SLIM, SLIM), Vec::new(), "the same edge on the helix is the thread");
    assert!(!law(&faces, thread(), to(MoveKind::Rapid, None), 4.0, SLIM, SLIM).is_empty(), "a rapid");
    assert!(!law(&faces, thread(), to(MoveKind::Feed, Some(300.0)), 4.0, SLIM, SLIM).is_empty(), "a straight feed");
}

/// 9/16-12 UNC on its 12.3032 mm bore with a 4 mm mill: a 2.5 mm shank reaches
/// 6.394 mm from the axis, 0.242 mm into the wall, inside the thread.
#[test]
fn a_shank_inside_the_major_circle_of_a_coarse_thread_is_refused() {
    let bore = ThreadBore { minor: 5.998_1, major: 7.143_75, wall: Some(6.151_6), ..thread() };
    let faces = plate_through(&[(6.151_6, TOP), (6.151_6, 0.0)], 6.6);
    let run = |shank: f64| law(&faces, bore, helix(7.143_75, 1.0), 2.0, shank, 0.9);
    assert_eq!(run(0.9), Vec::new());
    assert!(run(1.25).iter().any(|w| matches!(w, Warning::ShankHit { part: true, .. })), "{:?}", run(1.25));
}
