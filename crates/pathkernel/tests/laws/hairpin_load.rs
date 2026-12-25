//! #4895 step b3, law `hairpin_load` (review 6422323311 of PR #7639): the new material of each stroke. At each point of each move, the distance to the nearest path cut before it (the strokes of the earlier fronts, and the earlier moves of the stroke) is at most `HairpinInput::depth_limit` for a cut and a return and `turn_depth_limit` for the half circles; a plan that would break this is refused by name. `docs/design/path-kernel-k0-rev3.md` 4.3 and 5.1. The measure is computed here from the arcs, not by the stage.

use super::boundary_field::{circle, p, pocket};
use super::branch_order::order_of;
use super::distance_field::run;
use super::hairpin_kit::{control_4, diamond, dist, input};
use camcraft_pathkernel::hairpin::{Arc2, HAIRPIN_LOAD, HairpinPlan, MoveKind, Stroke, hairpin};
use camcraft_pathkernel::{Point2, Refusal, Stage, Verdict};
use std::f64::consts::TAU;

/// The distance (mm) between two points of the probe along a move.
const PROBE: f64 = 0.2;
/// The limits (mm) at the step 1.6, stated here so that a change of the stage does not move the law.
const CUT_LIMIT: f64 = 2.0;
const TURN_LIMIT: f64 = 3.2;

/// The distance (mm) of the point `q` to the arc `a`.
pub(super) fn to_arc(a: &Arc2, q: Point2) -> f64 {
    let (c, ends) = (a.centre(), dist(q, a.point(0.0)).min(dist(q, a.point(1.0))));
    let ang = (q.y - c.y).atan2(q.x - c.x);
    let delta = if a.sweep() >= 0.0 { (ang - a.start()).rem_euclid(TAU) } else { (a.start() - ang).rem_euclid(TAU) };
    if delta <= a.sweep().abs() { (dist(q, c) - a.radius()).abs().min(ends) } else { ends }
}

/// The deepest new material (mm) of the moves of the kind `kind` of the plan, over each stroke after the first front, cut in front order.
fn deepest(plan: &HairpinPlan, kind: MoveKind) -> f64 {
    deepest_with(plan, kind, |(_, o), (_, s)| o.front() < s.front())
}

/// The same for the cut order that `is_before` gives: it tells of two strokes, each with its place in the list, if the first one is cut before the second one.
fn deepest_with(plan: &HairpinPlan, kind: MoveKind, is_before: impl Fn((usize, &Stroke), (usize, &Stroke)) -> bool) -> f64 {
    let first = plan.strokes().iter().map(|s| s.front()).min().unwrap_or(0);
    let mut worst = 0.0_f64;
    for (at, s) in plan.strokes().iter().enumerate().filter(|(_, s)| s.front() > first) {
        let before: Vec<&Arc2> = plan.strokes().iter().enumerate().filter(|o| is_before(*o, (at, s))).flat_map(|(_, o)| o.moves().iter().map(|m| m.arc())).collect();
        for (i, m) in s.moves().iter().enumerate().filter(|(_, m)| m.kind() == kind) {
            let a = m.arc();
            let n = ((a.len() / PROBE).ceil() as usize).max(1);
            for k in 0..=n {
                let q = a.point(k as f64 / n as f64);
                let near = before.iter().copied().chain(s.moves().iter().take(i).map(|m| m.arc())).map(|b| to_arc(b, q)).fold(f64::MAX, f64::min);
                worst = worst.max(near);
            }
        }
    }
    worst
}

fn within(plan: &HairpinPlan, what: &str) {
    for kind in [MoveKind::Cut, MoveKind::Turn, MoveKind::Return, MoveKind::Biarc] {
        let limit = if matches!(kind, MoveKind::Cut | MoveKind::Return) { CUT_LIMIT } else { TURN_LIMIT };
        let w = deepest(plan, kind);
        assert!(w <= limit + 1.0e-6, "{what}: a {kind:?} move takes {w:.3} mm of new material, above {limit:.3}");
    }
}

#[test]
fn hairpin_load_control_4_and_the_diamond_take_at_most_the_limit_of_new_material() {
    assert!((input().depth_limit() - CUT_LIMIT).abs() <= 1e-9, "1.25 steps at the step 1.6");
    assert!((input().turn_depth_limit() - TURN_LIMIT).abs() <= 1e-9, "2 steps at the step 1.6");
    within(&control_4().plan, "control 4");
    within(&diamond().plan, "diamond R25");
}

/// The list of the plan is not a front order (#8082, `docs/decisions/8082-hairpin-list-reading.md`). The branches of one diamond front have one width, so the rank is the polar angle of the chosen start. The lower angle is the start where the two ends of a branch are at one distance from S (#8100, `docs/decisions/8100-branch-order-ties.md`), so each branch keeps its rank on each host. The list still puts a later front before an earlier front. The link stage (b4) orders the strokes.
#[test]
fn hairpin_load_the_list_of_the_diamond_is_not_a_cut_order_and_the_front_order_is() {
    let plan = &diamond().plan;
    let swaps = plan.strokes().iter().any(|s| plan.strokes().iter().any(|o| o.front() == s.front() + 1 && o.branch() == s.branch() && o.rank() != s.rank()));
    let not_front = plan.strokes().windows(2).any(|w| w[1].front() < w[0].front());
    assert!(not_front, "the list puts a later front before an earlier front");
    let listed = deepest_with(plan, MoveKind::Cut, |(i, _), (at, _)| i < at);
    let fronts = deepest(plan, MoveKind::Cut);
    assert!(fronts <= CUT_LIMIT + 1.0e-6, "the front order takes {fronts:.3} mm in one cut");
    assert!(!swaps, "a branch changes its rank from front to front, and the list order takes {listed:.3} mm in one cut");
    assert!(listed <= CUT_LIMIT + 1.0e-6, "stable ranks keep the list order at {listed:.3} mm");
}

/// The round pocket R50 with a round pin of the radius `pin`, planned from (28, 0) with the first front 12.
fn plan_pin(pin: f64) -> Result<HairpinPlan, Refusal> {
    let r = pocket(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 0.0), pin)]);
    let f = run(&r, p(28.0, 0.0), input().step(), 12.0);
    match hairpin(&r, &f, &order_of(&f), &input())? {
        Verdict::Done { out, .. } => Ok(out),
        v => panic!("a hairpin verdict is done or a refusal: {}", v.postable()),
    }
}

/// The plan of the pin `pin` is within the limits, or it is refused by the name of the depth rule.
fn within_or_refused(pin: f64) {
    match plan_pin(pin) {
        Ok(plan) => within(&plan, &format!("pocket R50 with a pin R{pin}")),
        Err(e) => {
            assert_eq!((e.stage(), e.reason()), (Stage::Hairpin, HAIRPIN_LOAD), "{e}");
            assert!(e.place().is_some() && e.fix_text().is_some());
        }
    }
}

/// Pin R4: the fronts before the landing of the biarc stay uncut and add up from front to front; then one stroke that starts at the start of its branch would take all of them in one pass (a cut 6.6 mm deep).
#[test]
fn hairpin_load_uncut_fronts_that_add_up_are_refused_and_never_cut_in_one_pass() {
    within_or_refused(4.0);
}

/// Pin R3: each cut is within its limit, and a biarc goes 3.65 mm from each path before it (the uncut front before its landing).
#[test]
fn hairpin_load_a_biarc_into_an_uncut_front_is_refused() {
    within_or_refused(3.0);
}

/// Pin R6: no front part adds up; the rule refuses nothing here.
#[test]
fn hairpin_load_a_pocket_without_a_stack_of_uncut_fronts_still_has_its_plan() {
    within(&plan_pin(6.0).unwrap(), "pocket R50 with a pin R6");
}
