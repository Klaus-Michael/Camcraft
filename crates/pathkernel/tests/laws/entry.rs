//! Finding 4 of the #4123 review: each proof names its place, and each
//! descent move of the entry stays in that place (law 5). A proof for
//! another place is refused, for every proof kind.

use super::common::{pts, square, square_region, tool};
use camcraft_pathkernel::entry::{
    Area, BAD_AREA, BAD_CHOICE, Entry, EntryChoice, EntryKind, HOLE_NEEDS_PLUNGE, Hole, NO_DESCENT, NO_HOLE, OFF_PROOF, PLUNGE_NOT_ALLOWED, Proof,
    WRONG_PROOF,
};
use camcraft_pathkernel::{Loop, Point2, Positive, Region, Stage};

fn area(x0: f64) -> Area {
    Area::new(square_region(x0, 0.0, 10.0)).unwrap()
}

fn pitch() -> Positive {
    Positive::new(Stage::Entry, 1.0).unwrap()
}

fn entry(kind: EntryKind, at: (f64, f64), proof: Proof, choice: &EntryChoice, plunge: bool) -> Result<Entry, &'static str> {
    let approach = pts(&[(at.0, at.1)]);
    Entry::new(kind, approach, pts(&[at, at]), proof, choice, tool(3.0, plunge)).map_err(|e| e.reason())
}

#[test]
fn each_entry_kind_needs_its_own_proof() {
    let c = EntryChoice::new(EntryKind::Helix, 2.0, vec![]).unwrap();
    let into = || Proof::IntoMaterial { area: area(0.0), angle_or_pitch: pitch() };
    assert!(entry(EntryKind::Air, (5.0, 5.0), Proof::InAir(area(0.0)), &c, false).is_ok());
    assert!(entry(EntryKind::ArcLead, (5.0, 5.0), Proof::InAir(area(0.0)), &c, false).is_ok());
    assert!(entry(EntryKind::ClearedColumn, (5.0, 5.0), Proof::InColumn(area(0.0)), &c, false).is_ok());
    assert!(entry(EntryKind::Helix, (5.0, 5.0), into(), &c, false).is_ok());
    assert!(entry(EntryKind::Ramp, (5.0, 5.0), into(), &c, false).is_ok());
    assert_eq!(entry(EntryKind::Helix, (5.0, 5.0), Proof::InAir(area(0.0)), &c, false).unwrap_err(), WRONG_PROOF);
    assert_eq!(entry(EntryKind::Air, (5.0, 5.0), Proof::InColumn(area(0.0)), &c, false).unwrap_err(), WRONG_PROOF);
    let hole = Hole::new(Point2::new(5.0, 5.0), 4.0).unwrap();
    assert_eq!(entry(EntryKind::Air, (5.0, 5.0), Proof::InHole(hole), &c, false).unwrap_err(), WRONG_PROOF);
    let none = Entry::new(EntryKind::Air, vec![], vec![], Proof::InAir(area(0.0)), &c, tool(3.0, false));
    assert_eq!(none.unwrap_err().reason(), NO_DESCENT);
}

#[test]
fn a_descent_outside_the_proved_area_is_refused_for_each_area_proof() {
    let c = EntryChoice::new(EntryKind::Helix, 2.0, vec![]).unwrap();
    let far = (25.0, 5.0);
    assert_eq!(entry(EntryKind::Air, far, Proof::InAir(area(0.0)), &c, false).unwrap_err(), OFF_PROOF);
    assert_eq!(entry(EntryKind::ClearedColumn, far, Proof::InColumn(area(0.0)), &c, false).unwrap_err(), OFF_PROOF);
    let into = Proof::IntoMaterial { area: area(0.0), angle_or_pitch: pitch() };
    assert_eq!(entry(EntryKind::Ramp, far, into, &c, false).unwrap_err(), OFF_PROOF);
    // On the boundary of the proved area within the tolerance is in it.
    assert!(entry(EntryKind::Air, (10.0, 5.0), Proof::InAir(area(0.0)), &c, false).is_ok());
    assert_eq!(Area::new(Region::empty()).unwrap_err().reason(), BAD_AREA);
}

#[test]
fn a_predrilled_entry_stays_in_a_known_hole() {
    let h = Hole::new(Point2::new(5.0, 5.0), 4.0).unwrap();
    let c = EntryChoice::new(EntryKind::Helix, 2.0, vec![h]).unwrap();
    assert!(entry(EntryKind::Predrilled, (5.0, 5.0), Proof::InHole(h), &c, false).is_ok());
    // The tool of radius 3 in a hole of radius 4: the centre may move 1 mm off the hole centre.
    assert!(entry(EntryKind::Predrilled, (6.0, 5.0), Proof::InHole(h), &c, false).is_ok());
    // The moves at (0,0) with the proof of the hole at (5,5): refused.
    assert_eq!(entry(EntryKind::Predrilled, (0.0, 0.0), Proof::InHole(h), &c, false).unwrap_err(), OFF_PROOF);
    assert_eq!(entry(EntryKind::Predrilled, (6.5, 5.0), Proof::InHole(h), &c, false).unwrap_err(), OFF_PROOF);
    let other = Hole::new(Point2::new(6.0, 5.0), 4.0).unwrap();
    assert_eq!(entry(EntryKind::Predrilled, (6.0, 5.0), Proof::InHole(other), &c, false).unwrap_err(), NO_HOLE);
    let wider = Hole::new(Point2::new(5.0, 5.0), 5.0).unwrap();
    assert_eq!(entry(EntryKind::Predrilled, (5.0, 5.0), Proof::InHole(wider), &c, false).unwrap_err(), NO_HOLE);
}

#[test]
fn a_plunge_needs_the_users_choice_and_a_plunging_tool() {
    let into = || Proof::IntoMaterial { area: area(0.0), angle_or_pitch: Positive::new(Stage::Entry, 90.0).unwrap() };
    let asked = EntryChoice::new(EntryKind::Plunge, 0.0, vec![]).unwrap();
    let other = EntryChoice::new(EntryKind::Ramp, 0.0, vec![]).unwrap();
    assert!(entry(EntryKind::Plunge, (5.0, 5.0), into(), &asked, true).is_ok());
    assert_eq!(entry(EntryKind::Plunge, (5.0, 5.0), into(), &asked, false).unwrap_err(), PLUNGE_NOT_ALLOWED);
    assert_eq!(entry(EntryKind::Plunge, (5.0, 5.0), into(), &other, true).unwrap_err(), PLUNGE_NOT_ALLOWED);
    assert_eq!(EntryChoice::new(EntryKind::Air, -1.0, vec![]).unwrap_err().reason(), BAD_CHOICE);
    assert!(Hole::new(Point2::new(f64::NAN, 0.0), 1.0).is_err());
}

/// The C-shaped area: the square (0,0)-(10,10) less the notch (3,3)-(10,7),
/// open to the right.
fn c_area() -> Area {
    let p = |x, y| Point2::new(x, y);
    let c = Loop::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 3.0), p(3.0, 3.0), p(3.0, 7.0), p(10.0, 7.0), p(10.0, 10.0), p(0.0, 10.0)]);
    Area::new(Region::new(vec![c.unwrap()]).unwrap()).unwrap()
}

/// The square (0,0)-(10,10) with the hole (4,4)-(6,6).
fn ring_area() -> Area {
    Area::new(Region::new(vec![square(0.0, 0.0, 10.0), square(4.0, 4.0, 2.0)]).unwrap()).unwrap()
}

fn walk(kind: EntryKind, approach: &[(f64, f64)], descent: &[(f64, f64)], proof: Proof) -> Result<Entry, &'static str> {
    let c = EntryChoice::new(EntryKind::Helix, 2.0, vec![]).unwrap();
    Entry::new(kind, pts(approach), pts(descent), proof, &c, tool(1.0, false)).map_err(|e| e.reason())
}

#[test]
fn a_descent_stretch_across_a_notch_or_a_hole_is_refused() {
    // #4557: each vertex is in the area, but the stretch between them leaves it.
    let across = walk(EntryKind::Air, &[(8.0, 1.0)], &[(8.0, 1.0), (8.0, 9.0)], Proof::InAir(c_area()));
    assert_eq!(across.unwrap_err(), OFF_PROOF);
    let into = || Proof::IntoMaterial { area: ring_area(), angle_or_pitch: pitch() };
    assert_eq!(walk(EntryKind::Ramp, &[(1.0, 1.0)], &[(1.0, 1.0), (9.0, 9.0)], into()).unwrap_err(), OFF_PROOF);
    assert_eq!(walk(EntryKind::Air, &[(5.0, 1.0)], &[(5.0, 1.0), (5.0, 9.0)], Proof::InAir(ring_area())).unwrap_err(), OFF_PROOF);
    // The move from the last approach point onto the first descent point is bound too.
    assert_eq!(walk(EntryKind::Air, &[(8.0, 1.0)], &[(8.0, 9.0)], Proof::InAir(c_area())).unwrap_err(), OFF_PROOF);
    assert_eq!(walk(EntryKind::ClearedColumn, &[(8.0, 1.0)], &[(8.0, 9.0)], Proof::InColumn(c_area())).unwrap_err(), OFF_PROOF);
    // A stretch round the notch, or on the boundary of the area, is held.
    assert!(walk(EntryKind::Air, &[(1.0, 1.0)], &[(1.0, 1.0), (1.0, 9.0), (8.0, 9.0)], Proof::InAir(c_area())).is_ok());
    assert!(walk(EntryKind::Air, &[(0.0, 1.0)], &[(0.0, 1.0), (0.0, 9.0)], Proof::InAir(c_area())).is_ok());
    assert!(walk(EntryKind::Air, &[(3.0, 3.0)], &[(3.0, 3.0), (3.0, 7.0), (10.0, 7.0)], Proof::InAir(c_area())).is_ok());
    assert!(walk(EntryKind::Ramp, &[(1.0, 1.0)], &[(1.0, 1.0), (9.0, 1.0), (9.0, 9.0)], into()).is_ok());
}

#[test]
fn a_predrilled_hole_narrower_than_a_tool_that_cannot_plunge_is_refused() {
    // #4557: the same rule as the pre-drilled stage (entry/hole.rs).
    let h = Hole::new(Point2::new(5.0, 5.0), 2.0).unwrap();
    let c = EntryChoice::new(EntryKind::Predrilled, 2.0, vec![h]).unwrap();
    assert_eq!(
        entry(EntryKind::Predrilled, (5.0, 5.0), Proof::InHole(h), &c, false).unwrap_err(),
        HOLE_NEEDS_PLUNGE
    );
    assert!(entry(EntryKind::Predrilled, (5.0, 5.0), Proof::InHole(h), &c, true).is_ok());
    let wide = Hole::new(Point2::new(5.0, 5.0), 3.0).unwrap();
    let c = EntryChoice::new(EntryKind::Predrilled, 2.0, vec![wide]).unwrap();
    assert!(entry(EntryKind::Predrilled, (5.0, 5.0), Proof::InHole(wide), &c, false).is_ok());
}
