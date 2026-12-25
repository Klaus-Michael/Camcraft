//! Provenance: original closed-can fixture from elementary turned-part geometry, for #5186.
//!
//! Coaxial bores in two plates with a closed air cavity between them must
//! not fold into one stepped hole across the cavity. A counterbore over a
//! through hole must still fold into one stepped hole.

use super::tests::{circle, circle_cw, ring_walls};
use super::{recognize, recognize_cross};
use crate::geometry::{Point3, Triangle};

const N: usize = 32;

/// Flat annulus between radii `r0 < r1` at height `z`. `up` gives a
/// facet normal of +Z (material below), else -Z (material above).
fn annulus(r0: f64, r1: f64, z: f64, up: bool) -> Vec<Triangle> {
    let (a, b) = (circle(0.0, 0.0, r0, N), circle(0.0, 0.0, r1, N));
    let at = |p: (f64, f64)| Point3::new(p.0, p.1, z);
    let mut t = Vec::new();
    for i in 0..N {
        let j = (i + 1) % N;
        for [p, q, r] in [[a[i], b[i], b[j]], [a[i], b[j], a[j]]] {
            t.push(if up {
                Triangle::new(at(p), at(q), at(r))
            } else {
                Triangle::new(at(p), at(r), at(q))
            });
        }
    }
    t
}

/// The reported can, reduced: outer R20, Z0..100, a 10 mm top plate
/// and a 10 mm bottom plate joined by a wall R15..R20, air inside.
/// `top` lists the bores of the top plate, outermost first, as
/// `(radius, z_low, z_high)`; the bottom plate has one D5 bore.
fn can(top: &[(f64, f64, f64)]) -> Vec<Triangle> {
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, 100.0);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 15.0, N), 10.0, 90.0));
    let mut upper = 20.0;
    let mut z_top = 100.0;
    for &(r, z0, z1) in top {
        m.extend(ring_walls(&circle_cw(0.0, 0.0, r, N), z0, z1));
        m.extend(annulus(r, upper, z_top, true));
        upper = r;
        z_top = z0;
    }
    // Cavity ceiling under the top plate, cavity floor, bottom face.
    m.extend(annulus(upper, 15.0, 90.0, false));
    m.extend(annulus(2.5, 15.0, 10.0, true));
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 2.5, N), 0.0, 10.0));
    m.extend(annulus(2.5, 20.0, 0.0, false));
    m
}

#[test]
fn coaxial_holes_split_by_a_cavity_stay_separate() {
    let mesh = can(&[(2.5, 90.0, 100.0)]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "only the top bore is a downward hole: {holes:?}");
    let h = holes[0];
    assert_eq!(h.entry_z, 100.0, "{h:?}");
    assert_eq!(h.floor_z, 90.0, "the floor is the cavity ceiling: {h:?}");
    assert_eq!(h.radius, 2.5);
    assert!(!h.stepped, "the cavity is not a counterbore: {h:?}");
    // Blind on purpose: the record cannot carry the cavity depth, so a
    // breakthrough allowance could reach the far plate (decision #5186).
    assert!(!h.through, "the floor opens into the cavity: {h:?}");
    // The bottom bore enters from below; no top-side tool reaches it.
    let cross = recognize_cross(&mesh);
    assert_eq!(cross.len(), 1, "{cross:?}");
    assert_eq!(cross[0].origin.z, 0.0);
    assert_eq!(cross[0].dir.z, 1.0);
    assert_eq!(cross[0].floor_d, -10.0);
    assert_eq!(cross[0].radius, 2.5);
    assert!(!cross[0].through, "the far end opens into the cavity");
}

#[test]
fn radial_holes_split_by_a_cavity_enter_from_their_own_faces() {
    // The same can on its side: old Z becomes X, winding intact.
    let rotate = |p: Point3| Point3::new(p.z, p.x, p.y);
    let mesh: Vec<Triangle> = can(&[(2.5, 90.0, 100.0)])
        .into_iter()
        .map(|t| Triangle::new(rotate(t.a), rotate(t.b), rotate(t.c)))
        .collect();
    assert!(recognize(&mesh).is_empty(), "{:?}", recognize(&mesh));
    let mut cross = recognize_cross(&mesh);
    cross.sort_by(|a, b| a.origin.x.total_cmp(&b.origin.x));
    assert_eq!(cross.len(), 2, "one hole from each face: {cross:?}");
    let (low, high) = (cross[0], cross[1]);
    assert_eq!((low.origin.x, low.dir.x), (0.0, 1.0), "{low:?}");
    assert_eq!((high.origin.x, high.dir.x), (100.0, -1.0), "{high:?}");
    for h in [low, high] {
        assert_eq!(h.floor_d, -10.0, "each plate is 10 mm: {h:?}");
        assert_eq!(h.radius, 2.5);
        assert!(!h.through, "the far end opens into the cavity: {h:?}");
    }
}

#[test]
fn a_counterbore_over_a_cavity_bore_is_still_one_stepped_hole() {
    let mesh = can(&[(4.0, 96.0, 100.0), (2.5, 90.0, 96.0)]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (100.0, 90.0), "{h:?}");
    assert_eq!(h.radius, 2.5);
    assert!(h.stepped, "the counterbore ring is a real step: {h:?}");
    assert!(!h.through, "{h:?}");
}

#[test]
fn a_back_counterbore_open_at_the_bottom_stays_one_stepped_hole() {
    // A plate Z0..10: D5 from the top, R4 from the open bottom face.
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, 10.0);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 2.5, N), 4.0, 10.0));
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 4.0, N), 0.0, 4.0));
    let holes = recognize(&m);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (10.0, 0.0), "{h:?}");
    assert_eq!(h.radius, 2.5);
    assert!(h.stepped && h.through, "{h:?}");
}

#[test]
fn a_sealed_cavity_is_not_a_hole() {
    // The can with no bores: the R15 wall faces its axis, but both of
    // its ends are capped, so no straight tool reaches it.
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, 100.0);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 15.0, N), 10.0, 90.0));
    m.extend(annulus(0.0, 20.0, 100.0, true));
    m.extend(annulus(0.0, 15.0, 90.0, false));
    m.extend(annulus(0.0, 15.0, 10.0, true));
    m.extend(annulus(0.0, 20.0, 0.0, false));
    assert!(recognize(&m).is_empty(), "{:?}", recognize(&m));
    assert!(recognize_cross(&m).is_empty(), "{:?}", recognize_cross(&m));
}

/// A plate Z0..20 with a D10 bore from face to face and a wider R6
/// chamber over `z0..z1` inside the bore.
fn grooved_plate(z0: f64, z1: f64) -> Vec<Triangle> {
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, 20.0);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 5.0, N), z1, 20.0));
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 6.0, N), z0, z1));
    m.extend(ring_walls(&circle_cw(0.0, 0.0, 5.0, N), 0.0, z0));
    m.extend(annulus(5.0, 20.0, 20.0, true));
    m.extend(annulus(5.0, 6.0, z1, false));
    m.extend(annulus(5.0, 6.0, z0, true));
    m.extend(annulus(5.0, 20.0, 0.0, false));
    m
}

#[test]
fn a_groove_in_a_through_bore_keeps_one_through_hole() {
    // An O-ring groove 4 mm long in a D10 bore: no longer than the bore
    // diameter, so it is no cavity. The Drill must go through.
    let mesh = grooved_plate(8.0, 12.0);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (20.0, 0.0), "{h:?}");
    assert_eq!(h.radius, 5.0);
    assert!(h.through, "the groove does not stop the drill: {h:?}");
    assert!(h.stepped, "the groove is a wider ring the record cannot show: {h:?}");
    assert!(recognize_cross(&mesh).is_empty(), "{:?}", recognize_cross(&mesh));
}

#[test]
fn a_chamber_longer_than_the_bore_diameter_splits_the_bore() {
    // The same plate with a 12 mm chamber: longer than D10, so it is an
    // enclosed cavity and the top bore is blind at its ceiling.
    let mesh = grooved_plate(4.0, 16.0);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (20.0, 16.0), "{h:?}");
    assert!(!h.through && !h.stepped, "{h:?}");
}

/// A closed plate of outer radius 20 mm with coaxial bores/steps listed
/// from the top face to the bottom face as `(radius, z_low, z_high)`.
fn stepped_plate(steps: &[(f64, f64, f64)]) -> Vec<Triangle> {
    let z_top = steps[0].2;
    let z_bot = steps[steps.len() - 1].1;
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), z_bot, z_top);
    m.extend(annulus(steps[0].0, 20.0, z_top, true));
    for &(r, z0, z1) in steps {
        m.extend(ring_walls(&circle_cw(0.0, 0.0, r, N), z0, z1));
    }
    for pair in steps.windows(2) {
        let (r_hi, z_mid, _) = pair[0];
        let (r_lo, _, _) = pair[1];
        if r_hi < r_lo {
            m.extend(annulus(r_hi, r_lo, z_mid, false));
        } else if r_hi > r_lo {
            m.extend(annulus(r_lo, r_hi, z_mid, true));
        }
    }
    m.extend(annulus(steps[steps.len() - 1].0, 20.0, z_bot, false));
    m
}

#[test]
fn a_stepped_chamber_of_groove_sized_walls_splits_the_bore() {
    // Two 6 mm chamber walls (R6 then R8) in a D10 bore: each individual
    // wall is <= 10 mm, but the contiguous chamber spans 12 mm > D10.
    let mesh = stepped_plate(&[
        (5.0, 16.0, 20.0),
        (6.0, 10.0, 16.0),
        (8.0, 4.0, 10.0),
        (5.0, 0.0, 4.0),
    ]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (20.0, 16.0), "{h:?}");
    assert_eq!(h.radius, 5.0);
    assert!(!h.through && !h.stepped, "{h:?}");
    let cross = recognize_cross(&mesh);
    assert_eq!(cross.len(), 1, "{cross:?}");
    assert_eq!((cross[0].origin.z, cross[0].dir.z, cross[0].floor_d), (0.0, 1.0, -4.0));
    assert_eq!(cross[0].radius, 5.0);
    assert!(!cross[0].through, "{cross:?}");
}

#[test]
fn a_stepped_chamber_with_a_narrower_middle_wall_splits_the_bore() {
    // Three 4 mm walls (R8, R6, R8) in a D10 bore: every wall is wider
    // than R5, and the contiguous chamber spans 12 mm > D10.
    let mesh = stepped_plate(&[
        (5.0, 16.0, 20.0),
        (8.0, 12.0, 16.0),
        (6.0, 8.0, 12.0),
        (8.0, 4.0, 8.0),
        (5.0, 0.0, 4.0),
    ]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (20.0, 16.0), "{h:?}");
    assert_eq!(h.radius, 5.0);
    assert!(!h.through && !h.stepped, "{h:?}");
    let cross = recognize_cross(&mesh);
    assert_eq!(cross.len(), 1, "{cross:?}");
    assert_eq!(cross[0].floor_d, -4.0);
    assert!(!cross[0].through, "{cross:?}");
}

#[test]
fn a_stepped_groove_within_the_bore_diameter_keeps_one_through_hole() {
    // Two 3 mm wider walls (R6 then R7) in a D10 bore: combined span is
    // 6 mm <= D10, so it is a stepped groove, not a cavity.
    let mesh = stepped_plate(&[
        (5.0, 14.0, 20.0),
        (6.0, 11.0, 14.0),
        (7.0, 8.0, 11.0),
        (5.0, 0.0, 8.0),
    ]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (20.0, 0.0), "{h:?}");
    assert_eq!(h.radius, 5.0);
    assert!(h.through && h.stepped, "{h:?}");
    assert!(recognize_cross(&mesh).is_empty(), "{:?}", recognize_cross(&mesh));
}

#[test]
fn a_stepped_cavity_narrower_than_the_top_bore_does_not_extend_the_bottom_bore() {
    // Top D10 bore (R5), R15 cavity (10 mm), R4 lower cavity step (70 mm,
    // narrower than top R5 but wider than bottom R2.5), bottom D5 bore.
    let mesh = stepped_plate(&[
        (5.0, 90.0, 100.0),
        (15.0, 80.0, 90.0),
        (4.0, 10.0, 80.0),
        (2.5, 0.0, 10.0),
    ]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.entry_z, h.floor_z), (100.0, 90.0), "{h:?}");
    assert_eq!(h.radius, 5.0);
    assert!(!h.through && !h.stepped, "{h:?}");
    let cross = recognize_cross(&mesh);
    assert_eq!(cross.len(), 1, "{cross:?}");
    assert_eq!((cross[0].origin.z, cross[0].dir.z, cross[0].floor_d), (0.0, 1.0, -10.0));
    assert_eq!(cross[0].radius, 2.5);
    assert!(!cross[0].through, "{cross:?}");
}

#[test]
fn a_double_counterbore_folds_into_one_stepped_hole_and_keeps_only_its_widest_ring() {
    // #7645: D6.6 through, D11 x 6.5 and D15 x 2 from the top of a 12 mm
    // plate. The fold keeps the narrow bore and the widest ring; the D11
    // step is in neither, so a pick must read the whole span between them.
    let mesh = stepped_plate(&[(7.5, 10.0, 12.0), (5.5, 5.5, 10.0), (3.3, 0.0, 5.5)]);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert_eq!((h.radius, h.entry_z, h.floor_z), (3.3, 12.0, 0.0), "{h:?}");
    assert!(h.through && h.stepped, "{h:?}");
    let rings = super::recognize_counterbores(&mesh);
    assert_eq!(rings.len(), 1, "{rings:?}");
    let c = rings[0];
    assert_eq!((c.radius, c.entry_z, c.floor_z, c.hole_radius), (7.5, 12.0, 10.0, 3.3), "{c:?}");
    assert!(c.at_mouth, "{c:?}");
}
