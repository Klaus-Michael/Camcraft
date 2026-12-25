//! #4895 step c1, law `rings_limit` (refusals): each refusal of the offset
//! rings guide is forced by name, with its stage and place
//! (`docs/design/path-kernel-k0-rev3.md` 2.4 and 5.4). `RINGS_NO_OPENING`:
//! an opening that no first ring reaches within the step, a deepest ring
//! with a part that the opening does not reach (control 4, the long slot);
//! `LOAD_OVER`: a ring with a part farther than the limit from what is cut
//! before it (a narrow arm); the inputs and the work bounds.

use super::boundary_field::{S4, STEP, TOL, control1, control4, p, pocket, poly};
use super::rings_limit::opening;
use camcraft_pathkernel::guide::rings::TOO_MANY_RINGS;
use camcraft_pathkernel::guide::rings_limit::{BAD_RINGS_INPUT, OPENING_OUTSIDE, Opening, RINGS_NO_OPENING, RINGS_TOO_LONG, RingsInput, rings_limit};
use camcraft_pathkernel::guide::{NOT_AN_AREA, STEP_ABOVE_DIAMETER};
use camcraft_pathkernel::load::LOAD_OVER;
use camcraft_pathkernel::{Chain, KernelRegion, Point2, Refusal, Region, Selection, Stage, ToolShape, WorkPlane, chain_region};

fn refused(r: &KernelRegion, o: &Opening, step: f64) -> Refusal {
    rings_limit(r, o, &RingsInput::new(step, TOL).unwrap()).unwrap_err()
}

#[test]
fn rings_limit_an_opening_far_from_the_first_ring_is_no_opening() {
    // Control 1, helix about (8, 0): the deepest ring (radius 1.6) is 3.4 from
    // the circle of radius 3 at its nearest: above the step with its tolerance.
    let e = refused(&control1(), &opening(p(8.0, 0.0), 3.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, RINGS_NO_OPENING));
    assert!(e.place().is_some() && e.fix_text().is_some_and(|t| t.contains("zigzag")), "the place and a fix: {e}");
}

#[test]
fn rings_limit_a_part_of_the_deepest_ring_that_the_opening_does_not_reach_is_no_opening() {
    // The helix about (4, 0): it reaches the near side of the deepest ring
    // (radius 1.6) but not its far side. A full-width slot there is not an opening.
    let e = refused(&control1(), &opening(p(4.0, 0.0), 3.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, RINGS_NO_OPENING));
    // Control 4 (the island): its deepest ring is a loop round the island; the helix touches it at one place.
    let r = control4();
    let e = refused(&r, &opening(p(S4.0, S4.1), 3.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, RINGS_NO_OPENING));
    // A long slot: the deepest ring is a thin loop as long as the slot.
    let slot = pocket(poly(&[(-60.0, -15.0), (60.0, -15.0), (60.0, 15.0), (-60.0, 15.0)]), vec![]);
    let e = refused(&slot, &opening(p(0.0, 0.0), 3.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, RINGS_NO_OPENING));
    assert!(e.place().is_some_and(|q| q.x.abs() > 10.0), "at the far end of the ring: {:?}", e.place());
}

#[test]
fn rings_limit_an_open_arm_bulges_the_levels_over_the_limit() {
    // A round pocket (radius 25) with an arm 14 wide to x = 50. The level
    // sets of the wall distance bulge toward the open arm: level 10 (radius
    // 4.8 on the far side) reaches 5.06 on the arm axis, 2.06 from level 11,
    // above the limit 1.68. The levels are not parallel there: refused at that
    // place (the bulge), not passed.
    let a0 = (7.0_f64 / 25.0).asin();
    let mut pts: Vec<Point2> =
        (0..=720).map(|i| a0 + (std::f64::consts::TAU - 2.0 * a0) * f64::from(i) / 720.0).map(|a| p(25.0 * a.cos(), 25.0 * a.sin())).collect();
    pts.extend([p(50.0, -7.0), p(50.0, 7.0)]);
    let r = pocket(pts, vec![]);
    let e = refused(&r, &opening(p(0.0, 0.0), 3.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, LOAD_OVER));
    assert!(e.place().is_some_and(|q| q.x > 3.0 && q.y.abs() < 2.0), "on the arm axis: {:?}", e.place());
    assert!(e.fix_text().is_some());
}

#[test]
fn rings_limit_an_opening_outside_the_area_is_refused() {
    let r = control1();
    // S outside the tool-centre area, and a circle that leaves it.
    for o in [opening(p(30.0, 0.0), 1.0), opening(p(0.0, 0.0), 22.0), opening(p(15.0, 0.0), 8.0)] {
        let e = refused(&r, &o, STEP);
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, OPENING_OUTSIDE), "{o:?}");
        assert!(e.place().is_some());
    }
}

#[test]
fn rings_limit_refuses_a_bad_input_when_it_is_made() {
    for (step, tol) in [(0.0, TOL), (-1.0, TOL), (f64::NAN, TOL), (f64::INFINITY, TOL), (STEP, 0.0), (STEP, f64::NAN), (STEP, -1e-3)] {
        let e = RingsInput::new(step, tol).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, BAD_RINGS_INPUT), "{step} {tol}");
    }
    for (at, radius) in [(p(f64::NAN, 0.0), 3.0), (p(0.0, f64::INFINITY), 3.0), (p(0.0, 0.0), -0.1), (p(0.0, 0.0), f64::NAN)] {
        assert_eq!(Opening::new(at, radius).unwrap_err().reason(), BAD_RINGS_INPUT, "{at:?} {radius}");
    }
    assert!(RingsInput::new(1e-9, 1e-9).is_ok() && Opening::new(p(0.0, 0.0), 0.0).is_ok());
}

#[test]
fn rings_limit_refuses_a_step_above_the_tool_diameter_and_the_work_bounds() {
    let r = control1();
    let o = opening(p(0.0, 0.0), 3.0);
    assert_eq!(refused(&r, &o, 8.5).reason(), STEP_ABOVE_DIAMETER);
    // 0.0005 mm: 41600 levels, above the 10000 rings; 0.05 mm: 416 levels
    // of about 100000 reads each, above the 4000000 of the stage.
    assert_eq!(refused(&r, &o, 0.0005).reason(), TOO_MANY_RINGS);
    assert_eq!(refused(&r, &o, 0.05).reason(), RINGS_TOO_LONG);
}

#[test]
fn rings_limit_refuses_a_region_that_is_not_an_area() {
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    let e = refused(&chains, &opening(p(0.0, 0.0), 1.0), STEP);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, NOT_AN_AREA));
}
