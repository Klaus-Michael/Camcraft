//! The proofs of the fitted ring ramp (#8583), each on its own.
//! Provenance: circles, straights and walls with closed-form distances.

use super::super::super::super::params::{FinishPattern, GapLink};
use super::*;

const R: f64 = 2.0;

fn p2(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn params() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.5),
        tool_diameter: 2.0 * R,
        tolerance: 0.02,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 0.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: true,
        entry_ramp: true,
        min_step: None,
        ramp_angle: 15.0,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

/// A wall in the plane `y`, wide and high.
fn wall(y: f64) -> Vec<Triangle> {
    vec![Triangle::new(p3(-90.0, y, -90.0), p3(90.0, y, -90.0), p3(0.0, y, 90.0))]
}

/// An arc whose two ends are clear and whose bow goes through a wall is
/// refused; the same ends the other way round pass.
#[test]
fn an_arc_is_proved_along_its_bow() {
    let p = params();
    let start = p3(-10.0, 0.0, 5.0);
    let leg = |ccw| [Leg { to: p3(10.0, 0.0, 4.0), arc: Some((p2(0.0, 0.0), ccw)) }];
    let up = certify(&wall(11.0), start, &leg(false), R, &p, Some(0.2));
    assert_eq!(up, Err("the ring ramp bites the wall".into()));
    assert_eq!(certify(&wall(11.0), start, &leg(true), R, &p, Some(0.2)), Ok(()));
    // A bow that keeps the ball radius from the wall is no bite.
    assert_eq!(certify(&wall(12.0), start, &leg(false), R, &p, Some(0.2)), Ok(()));
    // Three times the tolerance deep is one.
    assert!(certify(&wall(11.94), start, &leg(false), R, &p, Some(0.2)).is_err());
}

#[test]
fn a_fitted_move_steeper_than_the_ramp_angle_is_refused() {
    let p = params();
    let slope = 15.0_f64.to_radians().tan();
    let legs = |drop: f64| [Leg { to: p3(10.0, 0.0, 5.0 - drop), arc: None }];
    let start = p3(0.0, 0.0, 5.0);
    assert!(certify(&wall(50.0), start, &legs(10.0 * slope), R, &p, Some(slope)).is_ok());
    assert!(certify(&wall(50.0), start, &legs(10.2 * slope), R, &p, Some(slope)).is_err());
}

/// An open run shorter than the ramp: the zig-zag turns at the run's ends,
/// each leg is fitted on its own, and the length is not lost at a turn.
#[test]
fn an_open_run_zig_zags_in_a_few_arcs() {
    let p = params();
    let poly: Vec<Point2> = (0..=60).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_2 / 60.0).map(|a| p2(20.0 * a.cos(), 20.0 * a.sin())).collect();
    let (start, legs) = lay(&wall(90.0), &poly, false, 20.0, 0.0, R, &p, true, &Some).expect("the ramp is laid");
    assert!(legs.len() <= 6 && legs.iter().all(|l| l.arc.is_some()), "{} legs", legs.len());
    let end = legs.last().expect("a last leg").to;
    assert_eq!((end.x, end.y, end.z), (20.0, 0.0, 0.0));
    let mut b = PathBuilder::new(start);
    push_legs(&mut b, &legs, 300.0);
    let run: f64 = b
        .moves()
        .iter()
        .flat_map(|m| m.segments3(1e-4))
        .map(|(u, v)| {
            assert!((p2(u.x, u.y).x.hypot(u.y) - 20.0).abs() < 0.02, "off the run at {u:?}");
            (v.x - u.x).hypot(v.y - u.y)
        })
        .sum();
    let need = 20.0 / 15.0_f64.to_radians().tan();
    assert!(run > need - 0.02 && run < need * 1.01, "{run} mm of ramp for {need}");
}

/// Only a level cut above the ring counts, and the last one.
#[test]
fn the_cut_above_is_the_last_level_that_was_cut() {
    let mut b = PathBuilder::new(p3(0.0, 0.0, 20.0));
    for z in [8.0, 6.0] {
        b.push(MoveKind::Rapid, p3(0.0, 0.0, 20.0), None);
        b.push(MoveKind::Feed, p3(3.0, 0.0, z), Some(1.0));
        b.push(MoveKind::Feed, p3(9.0, 0.0, z), Some(1.0));
        b.push(MoveKind::Rapid, p3(9.0, 0.0, 20.0), None);
        b.push(MoveKind::Rapid, p3(0.0, 5.0, 20.0), None);
    }
    let (z, cuts) = cut_above(b.moves(), 4.0).expect("a cut stands above");
    assert_eq!((z, cuts.len()), (6.0, 1));
    assert_eq!(cut_above(b.moves(), 6.0).map(|c| c.0), Some(8.0));
    assert!(cut_above(b.moves(), 8.0).is_none());
    // On the cut, never beside it; and none out of reach.
    assert_eq!(on_cut(&cuts, p2(5.0, 0.4), 1.0, 0.01), Some(p2(5.0, 0.0)));
    assert_eq!(on_cut(&cuts, p2(5.0, 1.4), 1.0, 0.01), None);
}
