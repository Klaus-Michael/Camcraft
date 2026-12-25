//! Unit tests of the trochoidal slot's reach law (#8137): the cusp read on
//! the layout against the closed form, and both sides of the limit.
//!
//! Gate map: `camcraft_motion::machining2d::trochoid_reach`.

use super::super::trochoid_loops::{Chain, Layout, layout, layout_closed};
use super::{clears, permitted_cusp, wall_cusp};
use crate::geo2d::Point2;

const R: f64 = 5.0;

fn straight() -> Vec<Point2> {
    vec![Point2::new(0.0, 0.0), Point2::new(200.0, 0.0)]
}

fn lay(pts: &[Point2], b: f64, step: f64, fillet: f64, climb: bool) -> Layout {
    let ch = Chain::new(pts).expect("chain");
    layout(&ch, b, step, fillet, climb).expect("layout")
}

/// A half circle of radius `rad`, sampled finely.
fn half_circle(rad: f64) -> Vec<Point2> {
    (0..=720).map(|i| (f64::from(i) / 720.0 * std::f64::consts::PI).sin_cos()).map(|(s, c)| Point2::new(rad * c, rad * s)).collect()
}

#[test]
fn a_narrow_channel_leaves_the_cusp_of_two_discs() {
    // The loops are all but points: rounds `S` apart along the wall. The
    // cusp is square to the wall (#8158): two rounds tangent to it leave
    // `r - sqrt(r^2 - (S/2)^2)` of material standing between them.
    for step in [2.0, 5.0, 8.0] {
        let l = lay(&straight(), 0.01, step, 0.0, true);
        let want = R - (R * R - l.spacing * l.spacing / 4.0).max(0.0).sqrt();
        let got = wall_cusp(&l, R);
        assert!((got - want).abs() < 0.02 * want, "{step}: {got} against {want}");
    }
    assert!((permitted_cusp(10.0) - (R - R * 3.0f64.sqrt() / 2.0)).abs() < 1e-9);
}

#[test]
fn the_cusp_grows_with_the_step_and_reads_the_same_both_ways() {
    let mut last = 0.0;
    for step in [1.0, 2.0, 3.5, 5.0, 8.0, 10.0, 16.0] {
        let c = wall_cusp(&lay(&straight(), 3.0, step, 0.0, true), R);
        assert!(c > last, "{step}: {c} after {last}");
        for (fillet, climb) in [(1.0, true), (0.0, false), (1.0, false)] {
            let other = wall_cusp(&lay(&straight(), 3.0, step, fillet, climb), R);
            assert!((other - c).abs() < 1e-9, "{step}: {other} against {c}");
        }
        last = c;
    }
}

#[test]
fn the_outer_wall_of_a_curve_has_the_higher_cusp() {
    let flat = wall_cusp(&lay(&straight(), 3.0, 5.0, 0.0, true), R);
    for climb in [true, false] {
        let c = wall_cusp(&lay(&half_circle(30.0), 3.0, 5.0, 0.0, climb), R);
        // Climb around this circle ends the arcs on the inner wall, whose
        // points stand closer; the lead's wall is cut along a chord.
        assert!(if climb { c < flat } else { c > flat }, "climb {climb}: {c} against {flat}");
    }
}

#[test]
fn the_named_limit_is_accepted_and_a_step_past_it_is_not() {
    let pts = straight();
    let ch = Chain::new(&pts).expect("chain");
    let at = |s: f64| layout(&ch, 3.0, s, 1.0, true).map(|l| wall_cusp(&l, R));
    let try_step = |s: f64| clears(&layout(&ch, 3.0, s, 1.0, true).expect("layout"), s, 10.0, at);
    let why = try_step(10.0).expect_err("cusps").to_string();
    assert!(why.contains("forward step 10.000 mm") && why.contains("at most "), "{why}");
    let named: f64 = why.split("at most ").nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse().ok()).expect("a number");
    // The square cusp reaches the limit (one tool radius) at a spacing of
    // one tool radius; the arc bodies of this band hold a little past it.
    assert!((4.9..5.5).contains(&named), "{named}");
    assert!(try_step(named).is_ok());
    assert!(try_step(named + 0.2).is_err());
    // Two rounds one tool radius apart leave the permitted cusp between
    // them, and the loops stand `spacing <= step` apart, so a step of one
    // tool radius is accepted on every band whose gaps are that narrow.
    for b in [0.1, 1.0, 3.0, 10.0] {
        let l = layout(&ch, b, R, 0.0, true).expect("layout");
        assert!(wall_cusp(&l, R) <= permitted_cusp(10.0) + 1e-9, "band {b}");
    }
    // The bore's gap to the first loop is wider than that: it spans
    // `spacing + back`, and `back` grows with the band, so on a wide band
    // it stands over the permit even at one tool radius - 0.912 mm on this
    // 200 mm chain with a 90 mm channel and the 10 mm tool, at the wall
    // point three quarters along the gap - and the law refuses the step
    // there, naming 3.270 mm. Refused by name, never silent.
    let wide = layout(&ch, 40.0, R, 0.0, true).expect("layout");
    let cusp = wall_cusp(&wide, R);
    assert!(cusp > permitted_cusp(10.0), "{cusp}: the wide band's bore-to-loop gap stands over the limit");
    let at_wide = |s: f64| layout(&ch, 40.0, s, 0.0, true).map(|l| wall_cusp(&l, R));
    let why_wide = clears(&wide, R, 10.0, at_wide).expect_err("one tool radius is refused on the wide band").to_string();
    let wide_named: f64 = why_wide.split("at most ").nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse().ok()).expect("a number");
    assert!((3.0..R).contains(&wide_named), "{wide_named}: the named step is shorter than one tool radius");
}

#[test]
fn the_bore_to_first_loop_gap_is_read_not_pinned_to_zero() {
    // #8158 BLOCKER 1: the old reading read only the gaps between two
    // loops, so a one-loop slot always read zero and a step reaching the
    // slot's length was accepted with full-height material standing
    // between the bore and the end. The reviewer's example: a 10 mm tool
    // in a 16 mm wide, 15 mm long slot at step 16.
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(15.0, 0.0)];
    let ch = Chain::new(&pts).expect("chain");
    let l = layout(&ch, 3.0, 16.0, 0.0, true).expect("layout");
    assert_eq!(l.loops, 1, "the step lays out one loop");
    let cusp = wall_cusp(&l, R);
    assert!(cusp > permitted_cusp(10.0), "{cusp}: the bore-to-loop gap stands over the limit");
    let why = clears(&l, 16.0, 10.0, |s| layout(&ch, 3.0, s, 0.0, true).map(|l| wall_cusp(&l, R))).expect_err("refused").to_string();
    assert!(why.contains("full-height"), "{why}");
    // A closed ring reads finite on every gap, the bore's included.
    let mut ring = half_circle(30.0);
    ring.extend(half_circle(30.0).into_iter().skip(1).map(|p| Point2::new(-p.x, -p.y)));
    ring.pop();
    ring.push(ring[0]);
    let ch = Chain::new_closed(&ring).expect("closed");
    assert!(layout_closed(&ch, 3.0, 2.0, 0.0, true).is_some_and(|l| wall_cusp(&l, R).is_finite()));
}

#[test]
fn the_loop_to_loop_gap_is_read_on_a_chain_with_a_bend() {
    // #8158 review, mutation 3: every other layout in this file is decided
    // by the bore's gap to the first loop, so `wall_cusp` can skip the gap
    // from loop to loop - the first subject of #8137 - and stay green. This
    // chain is a 30 mm straight lead-in and then an arc of radius 30 mm
    // over 2.5 rad; at step 5 the reading is 0.731 mm (refused over the
    // 0.670 mm permit) and reads 0.618 mm (accepted) without the
    // loop-to-loop gap, so this test is the one that goes red.
    let mut pts = vec![Point2::new(0.0, 0.0), Point2::new(30.0, 0.0)];
    let turn = 2.5f64;
    let rad = 6.0 * R;
    pts.extend((1..=360).map(|i| {
        let t = -std::f64::consts::FRAC_PI_2 + turn * f64::from(i) / 360.0;
        Point2::new(30.0 + rad * t.cos(), rad + rad * t.sin())
    }));
    let l = lay(&pts, 3.0, 5.0, 1.0, false);
    assert!(l.loops >= 2, "{}: the chain lays out loops whose gaps the law must read", l.loops);
    let cusp = wall_cusp(&l, R);
    assert!(cusp > permitted_cusp(10.0), "{cusp}: the loop-to-loop gap stands over the limit");
    assert!((0.68..0.80).contains(&cusp), "{cusp}: the review reads 0.731 mm with the loop-to-loop gap and 0.618 mm without it");
    let ch = Chain::new(&pts).expect("chain");
    let why = clears(&l, 5.0, 10.0, |s| layout(&ch, 3.0, s, 1.0, false).map(|l| wall_cusp(&l, R)))
        .expect_err("the step is refused").to_string();
    assert!(why.contains("forward step 5.000 mm"), "{why}");
}