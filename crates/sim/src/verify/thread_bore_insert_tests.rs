//! Unit pins of the wire thread insert (STI) reading of the thread grant
//! (`thread_bore`, its module doc): our own synthetic M3 x 0.5 insert
//! bore; no vendor material consulted.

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

/// An M3 x 0.5 wire-insert bore (synthetic): the model draws the
/// insert's nominal r 1.5, the operation declares the STI minor
/// r 1.5648 and cuts the 0.2706 depth out to r 1.8354.
const STI_MINOR: f64 = 1.5648;
const STI_DEPTH: f64 = 0.2706;

fn sti(insert: Option<f64>) -> ThreadBore {
    ThreadBore { major: STI_MINOR + STI_DEPTH, insert, ..bore(STI_MINOR) }
}

/// The sweep whose tooth reaches `reach` from the axis: a 0.6 mm
/// tooth disc centred `reach - 0.6` out.
fn tooth(reach: f64) -> Point3 {
    Point3::new(reach - 0.6, 0.0, 15.0)
}

#[test]
fn a_declared_insert_bore_is_cut_to_its_declared_major() {
    // A fine round wall at the insert's nominal r 1.5.
    let w = wall(on(1.5, 0.0), on(1.5, 3.75));
    let at = tooth(STI_MINOR + STI_DEPTH);
    // Without the declaration the cap is the model's wall plus the
    // depth (1.77): the tooth at 1.835 convicts, as before.
    assert!(!excused(&[sti(None)], &w, at, at, 0.6, 0.005));
    // Declared, the nominal wall is the prep bore: cut to 1.835.
    assert!(excused(&[sti(Some(1.5))], &w, at, at, 0.6, 0.005));
    // Past the declared major (plus the allowance) it still convicts.
    let past = tooth(STI_MINOR + STI_DEPTH + 0.01);
    assert!(!excused(&[sti(Some(1.5))], &w, past, past, 0.6, 0.005));
}

/// A wall drawn inside the nominal's band but under the nominal
/// (r 1.42 for the r 1.5 insert) is the prep bore read where it
/// stands: the cap moves in by the same 0.08, as the minor-wall
/// reading's does, so the full STI cut past it convicts.
#[test]
fn a_wall_under_the_nominal_moves_the_insert_cap_in_with_it() {
    let w = wall(on(1.42, 0.0), on(1.42, 3.75));
    let full = tooth(STI_MINOR + STI_DEPTH);
    assert!(!excused(&[sti(Some(1.5))], &w, full, full, 0.6, 0.005));
    let shifted = tooth(1.42 + (STI_MINOR - 1.5) + STI_DEPTH);
    assert!(excused(&[sti(Some(1.5))], &w, shifted, shifted, 0.6, 0.005));
    // A wall drawn over the nominal grants no more than the declared major.
    let over = wall(on(1.56, 0.0), on(1.56, 3.75));
    let past = tooth(STI_MINOR + STI_DEPTH + 0.01);
    assert!(!excused(&[sti(Some(1.5))], &over, past, past, 0.6, 0.005));
}

#[test]
fn an_insert_nominal_that_is_not_the_models_wall_grants_nothing_more() {
    let w = wall(on(1.5, 0.0), on(1.5, 3.75));
    let at = tooth(STI_MINOR + STI_DEPTH);
    // A nominal r 1.3 is off the wall's band: today's reading stands
    // (the wall is the minor's, capped at 1.77), and the tooth convicts.
    assert!(!excused(&[sti(Some(1.3))], &w, at, at, 0.6, 0.005));
    // A wall off both bands is no wall of the bore at all.
    let far = wall(on(1.2, 0.0), on(1.2, 3.75));
    assert!(!excused(&[sti(Some(1.5))], &far, at, at, 0.6, 0.005));
    // A flat whose corners stand on the nominal circle is no wall either.
    let flat = wall(on(1.5, 0.0), on(1.5, 90.0));
    assert_eq!(sti(Some(1.5)).reach(&flat), None);
    // A nominal wider than the declared minor is no declaration.
    assert!(!sti(Some(1.6)).valid());
    assert!(!excused(&[sti(Some(1.6))], &w, at, at, 0.6, 0.005));
}

#[test]
fn an_insert_bore_keeps_the_mouth_and_floor_laws() {
    let b = sti(Some(1.5));
    let at = tooth(STI_MINOR + STI_DEPTH);
    // The top face around the nominal rim is the mouth: granted.
    let mouth = Triangle::new(Point3::new(1.5, 0.0, 20.0), Point3::new(4.0, 1.0, 20.0), Point3::new(4.0, -1.0, 20.0));
    assert!(excused(&[b], &mouth, at, at, 0.6, 0.005));
    // A blind floor is never the wall.
    let floor = Triangle::new(Point3::new(0.0, 0.0, 10.0), Point3::new(1.5, 0.0, 10.0), Point3::new(1.4, 0.5, 10.0));
    assert!(!excused(&[b], &floor, at, at, 0.6, 0.005));
}
