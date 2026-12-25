//! Unit pins of the thread opening's mouth and slot grants
//! (`thread_opening`): our own synthetic plates; no vendor material
//! consulted.

use super::*;
use crate::geo2d::Point2;

fn bore() -> ThreadBore {
    ThreadBore {
        xy: Point2::new(0.0, 0.0), minor: 5.0, major: 5.5, top: 20.0,
        exit: None, opening_floor: Some(10.0), wall: None, insert: None,
    }
}

// The positive-Y half of a slot end. The side crosses the bore's axis
// in plan. Its two triangles are sewn to the rim and the floor.
fn interrupted_bore() -> [Triangle; 6] {
    let p = Point3::new;
    let (a, b, c, d) = (p(0.0, 5.0, 14.0), p(0.0, 9.0, 14.0), p(0.0, 5.0, 20.0), p(0.0, 9.0, 20.0));
    let wall = p(-0.3, (25.0_f64 - 0.09).sqrt(), 14.0);
    let (f, g) = (p(2.0, 9.0, 14.0), p(2.0, 5.0, 14.0));
    [
        Triangle::new(a, c, wall),
        Triangle::new(a, b, c),
        Triangle::new(b, d, c),
        Triangle::new(b, a, f),
        Triangle::new(f, a, g),
        Triangle::new(p(-2.0, 5.1, 14.0), p(-1.0, 5.1, 14.0), p(-2.0, 5.4, 14.0)),
    ]
}

#[test]
fn only_the_connected_slot_wall_and_floor_are_proved() {
    let faces = interrupted_bore();
    let mut tagged: Vec<_> = opening_facets(&faces, &[bore()]).into_keys().collect();
    tagged.sort_unstable();
    assert_eq!(tagged, [1, 2, 3, 4]);
    let b = bore();
    let tip = Point3::new(2.0, 0.0, 14.0);
    assert!(b.holds_opening(tip, tip, 3.5, 0.01));
    assert!(!b.holds_opening(tip, tip, 3.52, 0.01));
}

#[test]
fn a_floor_crossing_the_minor_core_keeps_the_existing_law() {
    let mut faces = interrupted_bore();
    let a = faces[3].b;
    let intrudes = Point3::new(2.0, 2.0, 14.0);
    faces[3] = Triangle::new(faces[3].a, a, intrudes);
    faces[4] = Triangle::new(intrudes, a, Point3::new(2.0, 5.0, 14.0));
    assert!(opening_facets(&faces, &[bore()]).is_empty());
}

#[test]
fn a_disconnected_wrong_winding_or_through_wall_gets_no_grant() {
    let faces = interrupted_bore();
    assert!(opening_facets(&faces[1..], &[bore()]).is_empty());
    let mut flipped = interrupted_bore();
    let rim = &faces[0];
    flipped[0] = Triangle::new(rim.a, rim.c, rim.b);
    assert!(opening_facets(&flipped, &[bore()]).is_empty());
    assert!(opening_facets(&faces, &[ThreadBore { opening_floor: None, exit: Some(0.0), ..bore() }]).is_empty());
    assert!(opening_facets(&faces, &[ThreadBore { opening_floor: Some(15.0), ..bore() }]).is_empty());
}

const SIDES: usize = 96;
pub(super) const RIM: f64 = 5.0;
/// A ring of top-face vertices between the minor and major circles, so
/// the top face carries triangles in the crest's path with no rim vertex.
const RING: f64 = 5.25;

pub(in crate::verify) fn mouth_bore() -> ThreadBore {
    ThreadBore { xy: Point2::new(0.0, 0.0), minor: RIM, major: RIM + 0.5413, top: 20.0, exit: None, opening_floor: Some(10.0), wall: None, insert: None }
}

/// A 30 x 30 plate, Z 0..20, with a blind bore of radius [`RIM`] down to
/// Z 10 at its centre; closed and wound by each face's outward normal.
/// Returns the facets and the index of one top-face triangle on the
/// [`RING`] with no vertex on the rim.
pub(in crate::verify) fn mouth_plate() -> (Vec<Triangle>, usize) {
    let mut tris = Vec::new();
    let mut rimless = None;
    let mut tri = |a: Point3, b: Point3, c: Point3, want: Point3| {
        let n = (b - a).cross(c - a);
        tris.push(if n.dot(want) >= 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
        tris.len() - 1
    };
    let ang = |i: usize| std::f64::consts::TAU * (i % SIDES) as f64 / SIDES as f64;
    let ring = |r: f64, i: usize, z: f64| Point3::new(r * ang(i).cos(), r * ang(i).sin(), z);
    let sq = |i: usize, z: f64| {
        let (x, y) = (ang(i).cos(), ang(i).sin());
        let s = x.abs().max(y.abs());
        Point3::new(15.0 * x / s, 15.0 * y / s, z)
    };
    let (up, down) = (Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, -1.0));
    for i in 0..SIDES {
        let j = i + 1;
        let (a0, a1) = (ring(RIM, i, 20.0), ring(RIM, j, 20.0));
        let (b0, b1) = (ring(RING, i, 20.0), ring(RING, j, 20.0));
        let (s0, s1) = (sq(i, 20.0), sq(j, 20.0));
        tri(a0, a1, b1, up);
        tri(a0, b1, b0, up);
        let k = tri(b0, b1, s1, up);
        if i == 0 {
            rimless = Some(k);
        }
        tri(b0, s1, s0, up);
        let mid = ang(i) + std::f64::consts::PI / SIDES as f64;
        let inward = Point3::new(-mid.cos(), -mid.sin(), 0.0);
        let (w0, w1) = (ring(RIM, i, 10.0), ring(RIM, j, 10.0));
        tri(a0, a1, w1, inward);
        tri(a0, w1, w0, inward);
        tri(Point3::new(0.0, 0.0, 10.0), w0, w1, up);
        let (z0, z1) = (sq(i, 0.0), sq(j, 0.0));
        let out = Point3::new((s0.x + s1.x) * 0.5, (s0.y + s1.y) * 0.5, 0.0);
        tri(s0, s1, z1, out);
        tri(s0, z1, z0, out);
        tri(Point3::new(0.0, 0.0, 0.0), z0, z1, down);
    }
    (tris, rimless.expect("the first ring triangle"))
}

#[test]
fn only_the_upward_mouth_face_joined_to_the_rim_is_proved() {
    let (mut faces, rimless) = mouth_plate();
    let b = mouth_bore();
    let tagged = mouth_facets(&faces, &[b]);
    assert_eq!(tagged.get(&rimless), Some(&vec![0]), "the ring triangle is the bore's mouth");
    assert!(tagged.keys().all(|&i| b.plan_nearest(&faces[i]) <= b.major + CHORD_CREDIT));
    // An unrelated face at the entry height, in the same annulus, joined
    // to nothing; and the same face turned down.
    let p = Point3::new;
    let island = faces.len();
    faces.push(Triangle::new(p(5.3, -0.05, 20.0), p(5.9, 0.0, 20.0), p(5.3, 0.05, 20.0)));
    faces.push(Triangle::new(p(5.3, -0.05, 20.0), p(5.3, 0.05, 20.0), p(5.9, 0.0, 20.0)));
    let tagged = mouth_facets(&faces, &[b]);
    assert!(!tagged.contains_key(&island), "a face joined to no rim");
    assert!(!tagged.contains_key(&(island + 1)), "a downward face");
    // The ring triangle itself turned down: no longer sewn, never up.
    let t = faces[rimless];
    faces[rimless] = Triangle::new(t.a, t.c, t.b);
    assert!(!mouth_facets(&faces, &[b]).contains_key(&rimless));
    // Another bore's plane or axis proves nothing here.
    let (faces, _) = mouth_plate();
    assert!(mouth_facets(&faces, &[ThreadBore { top: 19.5, ..b }]).is_empty());
    assert!(mouth_facets(&faces, &[ThreadBore { xy: Point2::new(40.0, 0.0), ..b }]).is_empty());
}

/// #5267 review finding 2: the mouth grant is the cutting edge's on a
/// cutting arc. The same facet entered by the shank, the holder or a
/// rapid stays a finding. Radial bound: tip at 3.24 from the axis with
/// a 2.25 edge reaches 5.49, under the 5.5413 major circle.
#[test]
fn the_mouth_grant_is_the_cutting_edges_on_the_arc_only() {
    use super::super::probe::Cutter;
    use super::super::solid::{SolidLaw, solid_hits_threaded};
    use super::super::types::{ToolGeom, Warning};
    use crate::cl::{Move, MoveKind, Toolpath};
    let (faces, _) = mouth_plate();
    let law = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
    let run = |flute: f64, shank: (f64, f64), holder: (f64, f64), m: Move| {
        let geom = ToolGeom {
            radius: 2.25, nose_radius: 0.0, flute_len: flute,
            shank_radius: shank.0, shank_len: shank.1, holder_radius: holder.0, holder_len: holder.1,
        };
        let path = Toolpath { moves: vec![m], ..Toolpath::default() };
        solid_hits_threaded(&path, &faces, &Cutter::flat(&geom), &law, &[], &[mouth_bore()])
    };
    let (from, to) = (Point3::new(3.24, 0.0, 17.0), Point3::new(0.0, 3.24, 17.25));
    let arc = Move::new(MoveKind::Feed, from, to, Some(400.0)).with_arc(Point2::new(0.0, 0.0), true);
    // The edge (Z 17..22) crosses the mouth on the helix: the thread.
    assert_eq!(run(5.0, (2.0, 10.0), (2.0, 20.0), arc), Vec::new());
    // A 1 mm edge stays below the mouth; the shank (Z 18..28) crosses it.
    let shank = run(1.0, (2.25, 10.0), (2.0, 20.0), arc);
    assert!(shank.contains(&Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 }), "shank: {shank:?}");
    // A thin 1 mm shank stays clear; the holder (Z 19..39) crosses it.
    let holder = run(1.0, (1.0, 1.0), (2.25, 20.0), arc);
    assert!(holder.contains(&Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 }), "holder: {holder:?}");
    // The edge itself, on a rapid through the same mouth.
    let rapid = run(5.0, (2.0, 10.0), (2.0, 20.0), Move::new(MoveKind::Rapid, from, Point3::new(3.24, 0.0, 17.2), None));
    assert!(rapid.contains(&Warning::RapidInPart { at: 0 }), "rapid: {rapid:?}");
}
