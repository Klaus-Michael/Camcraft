//! #4895 step b3, law `hairpin_cover` (review of PR #7639, findings 1 and 2): the fronts of control 4 are cut (the D8 tool reaches each place between the first and the last front), and each move of the stage is inside the clearing region at each point, not only at the checks of the stage (exact polygon of the diamond at a small step). `docs/design/path-kernel-k0-rev3.md` 4.3 ("the new material of each stroke is at most the step", each move inside the clearing region) and 6.4.

use super::boundary_field::p;
use super::branch_order::order_of;
use super::distance_field::run;
use super::hairpin_kit::{closed_4, control_4, diamond, diamond_region, dist, input, uncut, wall_dist};
use camcraft_pathkernel::hairpin::{Arc2, HairpinInput, hairpin};
use camcraft_pathkernel::{Point2, Verdict};
use std::f64::consts::TAU;

/// The radius (mm) of the D8 tool.
const TOOL_R: f64 = 4.0;
/// The grid (mm) of the coverage probe.
const GRID: f64 = 0.8;
/// The distance (mm) of the point `q` to the arc `a` (exact: the circle where the angle of `q` is in the sweep, else the nearer end).
fn to_arc(a: &Arc2, q: Point2) -> f64 {
    let (c, ends) = (a.centre(), dist(q, a.point(0.0)).min(dist(q, a.point(1.0))));
    let ang = (q.y - c.y).atan2(q.x - c.x);
    let delta = if a.sweep() >= 0.0 { (ang - a.start()).rem_euclid(TAU) } else { (a.start() - ang).rem_euclid(TAU) };
    if delta <= a.sweep().abs() { (dist(q, c) - a.radius()).abs().min(ends) } else { ends }
}

#[test]
fn hairpin_cover_control_4_leaves_no_place_between_the_fronts_that_the_tool_does_not_reach() {
    let f = control_4();
    let arcs: Vec<&Arc2> = f.plan.strokes().iter().flat_map(|s| s.moves().iter().map(|m| m.arc())).collect();
    let (lo, hi) = (f.field.fronts()[0].rho(), f.field.fronts().last().unwrap().rho());
    let (mut n, mut missed, mut worst) = (0usize, 0usize, 0.0_f64);
    let mut x = -50.0;
    while x <= 50.0 {
        let mut y = -50.0;
        while y <= 50.0 {
            let q = p(x, y);
            if wall_dist(q) >= 0.0 && (lo..=hi).contains(&closed_4(q)) {
                n += 1;
                let near = arcs.iter().map(|a| to_arc(a, q)).fold(f64::MAX, f64::min);
                if near > TOOL_R + 0.01 {
                    missed += 1;
                    worst = worst.max(near);
                }
            }
            y += GRID;
        }
        x += GRID;
    }
    assert!(n > 5000, "{n} places probed");
    assert_eq!(missed, 0, "{missed} of {n} places between the first and the last front are not reached by the tool (the farthest {worst:.1} mm from each move)");
}

/// The least of `25 - 4.2 sqrt 2 - (|x| + |y|)` over the moves at 0.01 mm: below 0 is outside the clearing region of the diamond R25 (an exact polygon).
fn worst_outside(step: f64) -> f64 {
    let r = diamond_region(25.0);
    let f = run(&r, p(0.0, 0.0), step, 12.0);
    let order = order_of(&f);
    let Ok(Verdict::Done { out, .. }) = hairpin(&r, &f, &order, &HairpinInput::new(step, 0.001).unwrap()) else { panic!("a plan at the step {step}") };
    let room = 25.0 - 4.2 * std::f64::consts::SQRT_2;
    let mut worst = f64::MAX;
    for s in out.strokes() {
        for m in s.moves() {
            let a = m.arc();
            let n = ((a.len() / 0.01).ceil() as usize).max(1);
            for i in 0..=n {
                let q = a.point(i as f64 / n as f64);
                worst = worst.min(room - (q.x.abs() + q.y.abs()));
            }
        }
    }
    worst * std::f64::consts::FRAC_1_SQRT_2
}

#[test]
fn hairpin_cover_a_move_is_inside_the_clearing_region_between_two_checks_too() {
    for step in [1.6, 0.8, 0.4] {
        let w = worst_outside(step);
        assert!(w >= -1.0e-5, "step {step}: a move is {} mm outside the clearing region", -w);
    }
}

#[test]
fn hairpin_cover_each_stroke_leaves_at_most_the_limit_of_its_front_uncut() {
    let limit = input().uncut_limit();
    assert!((limit - 13.2).abs() <= 1e-9, "four wall stops at the step 1.6");
    let mut worst = 0.0_f64;
    for f in [control_4(), diamond()] {
        for s in f.plan.strokes() {
            let (left, total) = uncut(&f.field, s);
            worst = worst.max(left);
            assert!(left <= limit + 1e-6, "front {} branch {}: {left:.2} mm of {total:.2} uncut, above {limit}", s.front(), s.branch());
        }
    }
    assert!(worst > 1.0, "the measure sees the uncut ends ({worst})");
}
