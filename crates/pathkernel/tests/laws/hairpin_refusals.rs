//! #4895 step b3: each refusal of the hairpin stage by its name (`docs/design/path-kernel-k0-rev3.md` 4.3 and 8.1), each forced here by its own input; `HAIRPIN_DIRECTION` is forced by data in `hairpin/path.rs` (the field never gives a branch that turns both ways). `HAIRPIN_UNCUT` refuses one try of a stroke and the stage then takes another try (a smaller turn-back, or the start of the branch), so the last law here reads what the guard does to the plan of a real pocket, and `hairpin/fit.rs` forces the name by data (`docs/decisions/7936-hairpin-uncut-law.md`). A refusal names only finite numbers.

use super::boundary_field::{STEP, TOL, circle, p, pocket, poly};
use super::branch_order::order_of;
use super::distance_field::run;
use super::hairpin_kit::{control_4, diamond, diamond_region, input, plan_of, uncut};
use camcraft_pathkernel::hairpin::{BAD_HAIRPIN_INPUT, HAIRPIN_AHEAD, HAIRPIN_LEAVES, HAIRPIN_NO_ROOM, HairpinInput, hairpin};
use camcraft_pathkernel::{Refusal, Stage};

fn named(e: &Refusal, reason: &str) {
    assert_eq!((e.stage(), e.reason()), (Stage::Hairpin, reason), "{e}");
    let t = e.to_string();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
}

#[test]
fn hairpin_refuses_a_step_or_a_tolerance_that_is_not_valid() {
    for (step, tol) in
        [(0.0, 0.001), (-1.6, 0.001), (f64::NAN, 0.001), (1.6, f64::NAN), (f64::INFINITY, 0.001), (1.6, 0.0), (1.6, 1.6), (1.6, 2.0), (1.0e13, 0.001)]
            .into_iter()
    {
        named(&HairpinInput::new(step, tol).unwrap_err(), BAD_HAIRPIN_INPUT);
    }
    assert!(HairpinInput::new(1.6, 0.001).is_ok());
}

#[test]
fn hairpin_scales_the_turn_back_numbers_with_the_step() {
    let at = HairpinInput::new(1.6, 0.001).unwrap();
    assert!(at.diameters().iter().zip([5.0, 4.0, 3.2, 2.4]).all(|(a, b)| (a - b).abs() <= 1e-12));
    assert!((at.wall_stop() - 3.3).abs() <= 1e-12);
    let big = HairpinInput::new(3.2, 0.001).unwrap();
    assert!(big.diameters().iter().zip(at.diameters()).all(|(b, a)| (b - 2.0 * a).abs() <= 1e-12) && (big.wall_stop() - 6.6).abs() <= 1e-12);
}

#[test]
fn hairpin_refuses_an_order_that_is_not_the_order_of_the_field() {
    let (d, c) = (diamond(), control_4());
    named(&hairpin(&d.region, &c.field, &d.order, &input()).unwrap_err(), BAD_HAIRPIN_INPUT);
    named(&hairpin(&c.region, &d.field, &c.order, &input()).unwrap_err(), BAD_HAIRPIN_INPUT);
}

#[test]
fn hairpin_refuses_a_front_that_leaves_the_region() {
    // The field of the pocket R25, the region of the pocket R15: the fronts leave it.
    let d = diamond();
    let e = hairpin(&diamond_region(15.0), &d.field, &d.order, &input()).unwrap_err();
    named(&e, HAIRPIN_LEAVES);
    assert!(e.place().is_some());
}

#[test]
fn hairpin_refuses_a_step_that_puts_the_biarc_ahead_of_the_next_front() {
    // The field has the step 1.6; the stage is asked for 2.0: the biarc would end 2.0 on, past the next front.
    let d = diamond();
    let e = hairpin(&d.region, &d.field, &d.order, &HairpinInput::new(2.0, TOL).unwrap()).unwrap_err();
    named(&e, HAIRPIN_AHEAD);
}

#[test]
fn hairpin_refuses_a_stroke_that_no_turn_back_of_the_list_fits() {
    // A slot 18 wide, S 5.8 from its end wall: the front that just reaches the end wall is a sliver, narrower than the smallest hairpin.
    let hw = (18.0 + 8.4) / 2.0;
    let r = pocket(poly(&[(-40.0, -hw), (40.0, -hw), (40.0, hw), (-40.0, hw)]), vec![]);
    let f = run(&r, p(-30.0, 0.0), STEP, 12.0);
    let e = hairpin(&r, &f, &order_of(&f), &input()).unwrap_err();
    named(&e, HAIRPIN_NO_ROOM);
    assert!(e.place().is_some() && e.fix_text().is_some());
}

/// The input that forces the guard of `HAIRPIN_UNCUT`: the round pocket R40 with a round pin R3, planned from (20, 0) with the first front 13.1. On the fronts 11 and 12 the biarc lands far along branch 1, and the longest cut with the turn-back 5.0 leaves 13.28 and 14.60 mm of the front uncut. The guard refuses that cut, and the turn-back 4.0 cuts farther. Without the guard the plan is done too, and it keeps the cut that is too short.
#[test]
fn hairpin_refuses_a_cut_that_leaves_too_much_of_its_front_uncut_and_takes_the_next_turn_back() {
    // Four wall stops at the step 1.6, stated here so that a change of the stage does not move the law.
    const LIMIT: f64 = 13.2;
    let r = pocket(circle(p(0.0, 0.0), 40.0), vec![circle(p(0.0, 0.0), 3.0)]);
    let f = run(&r, p(20.0, 0.0), STEP, 13.1);
    let f = plan_of(r, f);
    for s in f.plan.strokes() {
        let (left, total) = uncut(&f.field, s);
        assert!(left <= LIMIT + 1e-6, "front {} branch {}: {left:.2} mm of {total:.2} uncut, above {LIMIT}", s.front(), s.branch());
    }
    let short: Vec<(usize, usize)> = f.plan.strokes().iter().filter(|s| (s.diameter() - 4.0).abs() <= 1e-9).map(|s| (s.front(), s.branch())).collect();
    assert_eq!(short, [(11, 1), (12, 1)], "the strokes that the guard moves to the turn-back 4.0");
}
