//! #4895 step b1: each refusal of the distance field stage by its name
//! (`docs/design/path-kernel-k0-rev3.md` 4.2 and 8.1), each forced here by
//! its own input. A refusal names only finite numbers.

use super::boundary_field::{S4, STEP, TOL, control1, control4, p, pick, pocket, poly};
use super::common::{square_region, tool};
use super::distance_field::{RHO0, input};
use camcraft_pathkernel::distance::{
    BAD_DIST_INPUT, DIST_NOT_PLANAR, DIST_TOO_MANY, DistInput, FRONTS_NOT_REACHED, MAX_DIST_COORD, MAX_DIST_WORK, distance_field,
};
use camcraft_pathkernel::entry::SEED_OUTSIDE;
use camcraft_pathkernel::{Bounds, Chain, MaterialSide, Refusal, Region, Selection, Stage, ToolShape, WorkPlane, chain_region, region};

fn named(e: &Refusal, reason: &str) {
    assert_eq!((e.stage(), e.reason()), (Stage::Distance, reason));
    let t = e.to_string();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
}

#[test]
fn distance_field_refuses_a_piece_that_s_cannot_reach() {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let plane = WorkPlane::setup_xy(-4.0).unwrap();
    // Two squares joined by a slot 6 wide: the tool D8 cannot pass it, so
    // the clearing region has two pieces; the far one has reflex vertices
    // at the mouth of the slot, which S does not reach either.
    let joined = pocket(
        poly(&[
            (-40.0, -15.0),
            (-10.0, -15.0),
            (-10.0, -3.0),
            (10.0, -3.0),
            (10.0, -15.0),
            (40.0, -15.0),
            (40.0, 15.0),
            (10.0, 15.0),
            (10.0, 3.0),
            (-10.0, 3.0),
            (-10.0, 15.0),
            (-40.0, 15.0),
        ]),
        vec![],
    );
    // Two apart squares: the far piece is convex, with no vertex to reach.
    let square = |x0: f64| Chain::closed(poly(&[(x0, -15.0), (x0 + 30.0, -15.0), (x0 + 30.0, 15.0), (x0, 15.0)])).unwrap();
    let apart = region(&Selection::new(vec![square(-40.0), square(10.0)]).unwrap(), MaterialSide::Inside, &bounds, plane, tool(4.0, false), 0.2).unwrap();
    for r in [joined, apart] {
        assert_eq!(r.planar().unwrap().center().loops().len(), 2, "two pieces");
        let e = distance_field(&r, &pick(&r, p(-25.0, 0.0), 3.0), &input(STEP, 4.0)).unwrap_err();
        named(&e, FRONTS_NOT_REACHED);
        assert!(e.place().is_some_and(|q| q.x > 10.0), "the place is in the far piece: {:?}", e.place());
    }
}

#[test]
fn distance_field_refuses_s_outside_the_region() {
    let far = pick(&control4(), p(S4.0, S4.1), 3.0);
    named(&distance_field(&control1(), &far, &input(STEP, RHO0)).unwrap_err(), SEED_OUTSIDE);
}

#[test]
fn distance_field_refuses_a_region_that_is_not_planar() {
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    let s = pick(&control4(), p(S4.0, S4.1), 3.0);
    named(&distance_field(&chains, &s, &input(STEP, RHO0)).unwrap_err(), DIST_NOT_PLANAR);
}

#[test]
fn distance_field_refuses_more_work_than_its_bound_before_any_front() {
    // The bound waits for the maintainer (`docs/decisions/4895-b1-distance-field.md`).
    assert_eq!(MAX_DIST_WORK, 2.0e9);
    // A step of 0.002 on control 4: tens of thousands of fronts. (Control 4
    // at the step 1.6 is within the bound: the law `distance_field`.)
    let r = control4();
    let e = distance_field(&r, &pick(&r, p(S4.0, S4.1), 3.0), &DistInput::new(0.002, RHO0, TOL).unwrap()).unwrap_err();
    named(&e, DIST_TOO_MANY);
}

#[test]
fn distance_field_refuses_bad_input_by_name() {
    let huge = MAX_DIST_COORD;
    let bad = [
        (0.0, RHO0, TOL),
        (-1.6, RHO0, TOL),
        (f64::NAN, RHO0, TOL),
        (f64::INFINITY, RHO0, TOL),
        (huge, RHO0, TOL),
        (STEP, 0.0, TOL),
        (STEP, f64::NAN, TOL),
        (STEP, huge, TOL),
        (STEP, RHO0, 0.0),
        (STEP, RHO0, f64::NAN),
        (STEP, RHO0, STEP),
        (STEP, RHO0, -TOL),
    ];
    for (i, (step, first, tol)) in bad.into_iter().enumerate() {
        let e = DistInput::new(step, first, tol).unwrap_err();
        assert_eq!(e.reason(), BAD_DIST_INPUT, "bad input {i}");
        named(&e, BAD_DIST_INPUT);
    }
    assert!(DistInput::new(STEP, RHO0, TOL).is_ok() && DistInput::new(1.0e11, 1.0e11, 1.0).is_ok());
}
