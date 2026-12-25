//! #4895 step c3, law `pocket_recipe_rows`: the recipe of 2D Pocket (Zigzag)
//! and Auto resolved to Zigzag (`docs/design/path-kernel-k0-rev3.md` 2.2
//! "Zigzag rows", `docs/decisions/4895-c3-pocket-recipes.md`). The rows run
//! through region, seed, rows guide, helix entry, the material reading of
//! each row on the stock that the rows before it left, and the link of each
//! row to the next. The finish of the rows has no stage (the closing ring is
//! not made by c2): the plan is incomplete with the lap band as its gap, and a
//! note says so. A pocket whose first row is too long for the helix opening is
//! refused by the guide (`ROWS_NO_ENTRY`).
//!
//! The control: the slot of 17 x 60 of `rows_limit` (tool D8, leave 0.2), S = (0, 0.3).

use super::boundary_field::{STEP, circle, p, poly};
use super::finish_lap::{OVERLAPS, SWEEPS};
use super::pocket_recipe::{leads, notes_of, plan_of, recipe, refused, setup};
use camcraft_pathkernel::guide::rows_limit::ROWS_NO_ENTRY;
use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::load::PLAN_TOL;
use camcraft_pathkernel::recipe_pocket::{Fill, Picked, PocketKind, RECIPE_ROWS_NO_FINISH};
use camcraft_pathkernel::{Stage, Verdict};

fn slot() -> super::pocket_recipe::Setup {
    setup(poly(&[(-8.5, -30.0), (8.5, -30.0), (8.5, 30.0), (-8.5, 30.0)]), vec![], p(0.0, 0.3))
}

#[test]
fn pocket_recipe_zigzag_runs_to_the_finish_and_is_incomplete_there_by_name() {
    let s = slot();
    for sweep in SWEEPS {
        let mut rc = recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 });
        rc.leads = leads(sweep, OVERLAPS[0]);
        let v = plan_of(&rc);
        let Verdict::Incomplete { out: plan, gaps, .. } = &v else { panic!("incomplete: {:?}", notes_of(&v)) };
        // The gap is the lap band: the tool-centre area at leave 0 (8.6+0.4 x 51.6+0.4 less 8.6 x 51.6).
        let band = (9.0 * 52.0) - (8.6 * 51.6);
        assert_eq!(gaps.list().len(), 1);
        assert!((gaps.list()[0].area_mm2() - band).abs() <= 1e-6, "the band {} for {band}", gaps.list()[0].area_mm2());
        assert!(notes_of(&v).iter().any(|t| t.contains("no finish stage")), "the missing stage is named: {:?}", notes_of(&v));
        assert!(plan.finish.is_none() && plan.arcs.is_empty(), "no finish is made");
        let Fill::Rows(g) = &plan.fill else { panic!("rows") };
        assert!(g.spacing() <= STEP && g.rows().len() == 34, "34 rows at most the step apart: {} {}", g.rows().len(), g.spacing());
        assert_eq!(plan.hops.len(), g.rows().len(), "one hop from the flat circle to the first row, one between each two rows");
    }
}

#[test]
fn pocket_recipe_zigzag_reads_each_row_on_the_stock_the_rows_before_it_left() {
    // a5 on the whole serpentine reads the turn between two rows high (LOAD_OVER at row 19,
    // `4895-c2-rows-limit.md`); one row at a time on the stock left, the rows pass within the limit.
    let s = slot();
    let v = plan_of(&recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 }));
    let l = &v.out().unwrap().load;
    assert!(l.worst <= STEP * (1.0 + PLAN_TOL) && l.resolution < STEP * PLAN_TOL, "load {} (resolution {})", l.worst, l.resolution);
    assert!(l.worst >= 1.4, "and it is about the spacing 1.5636: {}", l.worst);
    assert!(l.reads >= 34 * 10, "each row was read: {}", l.reads);
}

#[test]
fn pocket_recipe_auto_resolved_to_zigzag_is_the_zigzag_plan_with_its_note() {
    let s = slot();
    let zig = plan_of(&recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 }));
    let auto = plan_of(&recipe(&s, PocketKind::Auto(Picked::Zigzag { angle_deg: 0.0 })));
    assert_eq!(zig.out(), auto.out());
    assert!(notes_of(&auto).iter().any(|t| t == "Auto resolved to Zigzag (zigzag rows)"), "{:?}", notes_of(&auto));
}

#[test]
fn pocket_recipe_zigzag_on_the_round_pocket_is_refused_by_the_guide_for_its_first_row() {
    // Open question 1 of c2: the first row of the round pocket is a slot in virgin stock.
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    for kind in [PocketKind::Zigzag { angle_deg: 0.0 }, PocketKind::Auto(Picked::Zigzag { angle_deg: 30.0 })] {
        let e = refused(&recipe(&s, kind));
        assert_eq!((e.stage(), e.reason()), (Stage::Guide, ROWS_NO_ENTRY), "{kind:?}");
    }
}

#[test]
fn pocket_recipe_zigzag_without_a_leave_has_no_band_and_is_refused_by_name() {
    let s = slot();
    let mut rc = recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 });
    rc.leave = 0.0;
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), (Stage::Finish, RECIPE_ROWS_NO_FINISH));
}

#[test]
fn pocket_recipe_zigzag_hops_are_stays_or_lifts_with_a_name() {
    let s = slot();
    let v = plan_of(&recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 }));
    let hops = &v.out().unwrap().hops;
    let lifts = hops.iter().filter(|h| matches!(h, Hop::Lift(_))).count();
    let said = notes_of(&v).iter().any(|t| t.contains("hop(s) lift"));
    assert_eq!(lifts > 0, said, "each lift is counted in a note: {lifts} lift(s)");
}
