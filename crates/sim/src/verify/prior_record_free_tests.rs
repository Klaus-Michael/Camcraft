//! The #8703 record-free read pins, moved from `prior_tests.rs` unchanged to
//! keep that file under the 400-line law.

use super::*;
use crate::cl::Move;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// #8703: a record-free prior of a laid bar reads a through hole as air, not
/// as phantom stock. The tiles still carry the cut, so the column tops answer
/// the read after a same-setup prior dropped the records (#8212), and a
/// column whose top is not above the bar's own analytic underside is air -
/// the bar does not reach below its floor. The deciding row
/// (issuecomment-8040827403 on #8703): a through hole generates with the
/// records kept and is refused on the pre-fix head with stock "below the
/// underside of the bar". This pin is red on that head and green with the
/// floor rule.
#[test]
fn prior_material_top_reads_a_record_free_laid_bar_through_hole_as_air() {
    use crate::stock_sim::{simulate, SimOp};

    // A D40 bar laid along X (axis at z 0, z -20..20), a 118 degree drill of
    // D6.6 at y 15 with its point at z -18.3, fully through the bar.
    let cell = 0.5;
    let mut dex = Dexel::laid_cylinder(40.0, 60.0, true, cell).expect("laid bar");
    // cot(59 deg): the cone parameter of a 118 degree drill point; the full
    // diameter is reached at z -16.3, above the tip at -18.3.
    let cot_half_angle = 1.0 / (59.0_f64.to_radians().tan());
    let drill = Move {
        kind: MoveKind::Feed,
        from: Point3::new(30.0, 15.0, 20.0),
        to: Point3::new(30.0, 15.0, -18.3),
        feed: Some(500.0),
        arc: None,
        axis: None,
        rotary: None,
    };
    let drill_moves = [drill];
    let ops = [SimOp { moves: &drill_moves, radius: 3.3, ball: false, cone: Some(cot_half_angle), corner: None }];
    simulate(&mut dex, &ops).expect("the drill cuts the laid bar");

    let hole = Point2::new(30.0, 15.0);
    let read_r = 3.3 - cell;

    // With the cut records kept, the exact read sees the open hole as air.
    let with_records = prior_material_top(&Columns::of_grid(&dex), hole, read_r, 1e-6);
    assert_eq!(with_records, Some(f64::NEG_INFINITY), "the carried records read air at the through hole");

    // The same-setup prior drops the records (#8212). The tiles still carry
    // the cut, and the record-free read must still see the open hole as air,
    // not a phantom cone top below the bar's underside.
    dex.drop_cut_records();
    let record_free = prior_material_top(&Columns::of_grid(&dex), hole, read_r, 1e-6);
    assert_eq!(
        record_free,
        Some(f64::NEG_INFINITY),
        "the record-free prior reads the open hole as air, not phantom stock below the bar underside"
    );
}

/// #8703 review question 1: the floor rule belongs to a prior whose cut
/// records are gone (#8212). A bar that still holds its records keeps the
/// exact read as its answer; when that read fails over its budget, the
/// caller falls back to the conservative column tops - the fail-closed law
/// of `prior_material_top` and main's behaviour - not to the floor rule.
/// This pin forces that state: a recorded bar, and a read disc whose exact
/// scan exceeds the read budget (273 through drills, a disc of 45k columns).
/// The through cuts leave every covered tile below the bar's analytic floor,
/// where the floor rule answers air and the column tops answer the recorded
/// heights: the two answers differ exactly on this state, and the gate sends
/// the caller to the column tops - main's behaviour. A recorded grid's tiles
/// are not proven air (they are the lying bar of #8703), so the floor rule
/// does not read them.
#[test]
fn prior_material_top_over_the_exact_read_budget_keeps_the_conservative_column_tops() {
    use crate::stock_sim::{simulate, SimOp};

    // A D40 bar laid along X (axis z 0, underside -sqrt(400 - y*y)), cell
    // 0.1, with 273 D6.6 118-degree drills fully through it on a 21 x 13
    // grid (x 18..42 step 1.2, y -12..12 step 2). Every column under the
    // read disc (30, 0) r 12 then stands in a drill footprint, and every
    // drill cone stays below the local underside (the full diameter is
    // reached at z -20.52, below the -20 underside at y 0).
    let cell = 0.1;
    let mut dex = Dexel::laid_cylinder(40.0, 60.0, true, cell).expect("laid bar");
    let cot_half_angle = 1.0 / (59.0_f64.to_radians().tan());
    let mut drills = Vec::new();
    let mut iy = 0;
    while iy < 13 {
        let mut ix = 0;
        while ix < 21 {
            let (x, y) = (18.0 + ix as f64 * 1.2, -12.0 + iy as f64 * 2.0);
            drills.push(Move {
                kind: MoveKind::Feed,
                from: Point3::new(x, y, 22.0),
                to: Point3::new(x, y, -22.5),
                feed: Some(500.0),
                arc: None,
                axis: None,
                rotary: None,
            });
            ix += 1;
        }
        iy += 1;
    }
    let ops = [SimOp { moves: &drills, radius: 3.3, ball: false, cone: Some(cot_half_angle), corner: None }];
    simulate(&mut dex, &ops).expect("the drills cut the laid bar");

    let q = Point2::new(30.0, 0.0);
    // The records stand and the exact read exceeds its budget: it answers
    // no top, and the fail-closed law sends the caller to the column tops.
    let exact = dex.carried_top_in_disk(q, 12.0, 1e-6);
    assert!(
        matches!(exact, Some(Err(ref m)) if m.contains("read budget")),
        "the recorded bar's exact read fails over its budget: {exact:?}"
    );
    // The deciding row: every covered column was cut through the bar, so
    // every tile under the disc stands below the analytic floor (the drill
    // cones reach -22.5 at the axis). The floor rule counts those tiles as
    // air and answers air; the column tops answer the recorded heights
    // below the underside. The prior must give the column tops here.
    let k = dex.col(q).expect("the centre column");
    assert!(dex.top_at(k) < -20.0, "the centre column stands below the underside at y 0: {}", dex.top_at(k));
    let cols = Columns::of_grid(&dex);
    let top = prior_material_top(&cols, q, 12.0, 1e-6);
    let hull = prior_surface(&cols, q, 12.0);
    assert_eq!(
        top, hull,
        "over the budget a recorded bar falls to the conservative column tops, not to the floor rule"
    );
    // The floor rule keeps its place for a record-free prior, where the
    // tiles are the only honest read (#8212); the record gate keeps it off
    // a recorded grid, whose exact read is the answer or nothing.
    assert_eq!(
        dex.record_free_top_in_disk(q, 12.0),
        None,
        "the record gate keeps the floor rule off a recorded grid"
    );
}

/// #8703 review question 2: a height that is not a number is unreadable,
/// not air. The column-top law refuses on it (`visit_disc_columns` answers
/// `None`), but the record-free read's `max` ignores NaN: it would drop the
/// column and answer the tops around it - a lower stock top in place of the
/// refusal. The read must refuse too, and the prior stays refused.
#[test]
fn a_height_that_is_not_a_number_refuses_the_record_free_read() {
    let mut dex = Dexel::laid_cylinder(40.0, 60.0, true, 0.5).expect("laid bar");
    // A record-free prior (the state the floor rule reads, #8212): the NaN
    // refusal is what this pin tests, not the record gate.
    dex.drop_cut_records();
    let q = Point2::new(30.0, 0.0);
    let k = dex.col(q).expect("q stands on a column");
    // One column under the read disc carries a height that is not a number.
    dex.set(k + 1, f64::NAN);
    assert!(dex.top_at(k + 1).is_nan(), "the fixture puts the NaN height in the tile");
    // The column-top law refuses on it (main's fallback answers no top):
    assert!(prior_surface(&Columns::of_grid(&dex), q, 3.0).is_none(), "the column-top law refuses a NaN height");
    // The record-free read refuses too; it does not answer the columns
    // around the NaN:
    assert_eq!(dex.record_free_top_in_disk(q, 3.0), None, "a NaN height refuses the record-free read");
    // End to end the prior answers no stock top at all:
    assert!(prior_material_top(&Columns::of_grid(&dex), q, 3.0, 1e-6).is_none(), "the prior refuses a NaN height end to end");
}
