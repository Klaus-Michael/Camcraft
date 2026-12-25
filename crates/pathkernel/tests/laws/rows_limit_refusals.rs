//! #4895 step c2, law `rows_limit` (refusals): each refusal of the zigzag
//! rows guide is forced by name, with its stage and place
//! (`docs/design/path-kernel-k0-rev3.md` 2.4 and 5.4). `ROWS_NO_ENTRY`: a
//! first row that the opening does not reach within the step (a full-width
//! slot is not an entry); `LOAD_OVER`: a row with a part farther than the
//! limit from what is cut before it (a row longer than its neighbour); the
//! inputs and the work bounds.

use super::boundary_field::{STEP, TOL, control1, p, pocket, poly};
use super::rings_limit::opening;
use super::rows_limit::slot;
use camcraft_pathkernel::guide::rings_limit::{OPENING_OUTSIDE, Opening};
use camcraft_pathkernel::guide::rows::TOO_MANY_ROWS;
use camcraft_pathkernel::guide::rows_limit::{BAD_ROWS_INPUT, ROWS_NO_ENTRY, ROWS_TOO_LONG, RowsInput, rows_limit};
use camcraft_pathkernel::guide::{NOT_AN_AREA, STEP_ABOVE_DIAMETER};
use camcraft_pathkernel::load::{LOAD_OVER, PLAN_TOL};
use camcraft_pathkernel::{Chain, KernelRegion, Refusal, Region, Selection, Stage, ToolShape, WorkPlane, chain_region};

fn refused(r: &KernelRegion, o: &Opening, step: f64, angle: f64) -> Refusal {
    rows_limit(r, o, &RowsInput::new(step, TOL, angle).unwrap()).unwrap_err()
}

#[test]
fn rows_limit_a_row_that_the_opening_does_not_reach_is_no_entry() {
    // The slot 17 x 60 with its rows along the long side (angle 90): each row
    // is 51.6 long, and the opening reaches only its middle. A full-width
    // slot is not an entry: refused at the far end of the first row.
    let e = refused(&slot(), &opening(p(0.0, 0.0), 3.0), STEP, 90.0);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, ROWS_NO_ENTRY));
    assert!(e.place().is_some_and(|q| q.y.abs() > 20.0), "at the far end of the first row: {:?}", e.place());
    assert!(e.fix_text().is_some());
    // A round pocket: its widest row is 41.6 long.
    let e = refused(&control1(), &opening(p(0.0, 0.0), 3.0), STEP, 0.0);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, ROWS_NO_ENTRY));
    // A helix too small for the first row of the short slot: radius 0 reaches 1.68 only.
    let e = refused(&slot(), &opening(p(0.0, 0.3), 0.0), STEP, 0.0);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, ROWS_NO_ENTRY));
}

#[test]
fn rows_limit_a_row_longer_than_the_row_before_it_is_over_the_limit() {
    // A stepped slot: 17 wide up to y = 10, then 40 wide. From the row through
    // S upward, the first row above the step is longer than its neighbour; its
    // ends are far from anything cut before: refused at that place, not passed.
    let r = pocket(poly(&[(-8.5, -30.0), (8.5, -30.0), (8.5, 10.0), (20.0, 10.0), (20.0, 30.0), (-20.0, 30.0), (-20.0, 10.0), (-8.5, 10.0)]), vec![]);
    let e = refused(&r, &opening(p(0.0, 0.3), 3.0), STEP, 0.0);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, LOAD_OVER));
    assert!(e.place().is_some_and(|q| q.y > 5.0 && q.x.abs() > 4.3), "at the end of the longer row: {:?}", e.place());
    assert!(e.fix_text().is_some());
}

#[test]
fn rows_limit_an_opening_outside_the_area_is_refused() {
    let r = slot();
    for o in [opening(p(30.0, 0.0), 1.0), opening(p(0.0, 0.0), 22.0), opening(p(3.0, 0.0), 3.0)] {
        let e = refused(&r, &o, STEP, 0.0);
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, OPENING_OUTSIDE), "{o:?}");
        assert!(e.place().is_some());
    }
}

#[test]
fn rows_limit_refuses_a_bad_input_when_it_is_made() {
    for (step, tol, angle) in [
        (0.0, TOL, 0.0),
        (-1.0, TOL, 0.0),
        (f64::NAN, TOL, 0.0),
        (f64::INFINITY, TOL, 0.0),
        (STEP, 0.0, 0.0),
        (STEP, f64::NAN, 0.0),
        (STEP, -1e-3, 0.0),
        (STEP, TOL, f64::NAN),
        (STEP, TOL, f64::INFINITY),
    ] {
        let e = RowsInput::new(step, tol, angle).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, BAD_ROWS_INPUT), "{step} {tol} {angle}");
    }
    assert!(RowsInput::new(1e-9, 1e-9, -720.0).is_ok());
}

#[test]
fn rows_limit_refuses_a_step_above_the_tool_diameter_and_the_work_bounds() {
    let (r, o) = (slot(), opening(p(0.0, 0.3), 3.0));
    assert_eq!(refused(&r, &o, 8.5, 0.0).reason(), STEP_ABOVE_DIAMETER);
    // 0.0005 mm: 103200 rows, above the 100000 rows; 0.05 mm: 1032 rows of
    // 8.6 mm read every 0.00125 mm, above the 4000000 reads of the stage.
    assert_eq!(refused(&r, &o, 0.0005, 0.0).reason(), TOO_MANY_ROWS);
    assert_eq!(refused(&r, &o, 0.05, 0.0).reason(), ROWS_TOO_LONG);
}

#[test]
fn rows_limit_refuses_a_region_that_is_not_an_area() {
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    let e = refused(&chains, &opening(p(0.0, 0.0), 1.0), STEP, 0.0);
    assert_eq!((e.stage(), e.reason()), (Stage::Guide, NOT_AN_AREA));
}

/// The class of the #7689 review: a tolerance is never read as cleared
/// stock. It is the shortest row and the margin of the coverage guard, so
/// above the plan tolerance it is refused by name; at the plan tolerance
/// every row of the slot is cut.
#[test]
fn rows_limit_a_tolerance_never_counts_as_cleared_stock() {
    for tol in [PLAN_TOL * 1.001, 1.0, 100.0] {
        let big = RowsInput::new(STEP, tol, 0.0).unwrap_err();
        assert_eq!((big.stage(), big.reason()), (Stage::Guide, BAD_ROWS_INPUT), "{tol}");
        assert!(big.to_string().contains("at most the plan tolerance"), "{big}");
    }
    let (r, o) = (slot(), opening(p(0.0, 0.3), 3.0));
    let v = rows_limit(&r, &o, &RowsInput::new(STEP, PLAN_TOL, 0.0).unwrap()).unwrap();
    assert!(v.postable());
    let fine = rows_limit(&r, &o, &RowsInput::new(STEP, TOL, 0.0).unwrap()).unwrap();
    assert_eq!(v.out().unwrap().rows().len(), fine.out().unwrap().rows().len(), "no row is dropped for the tolerance");
}
