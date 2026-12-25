//! The plunge pin of the swept-ball guard (#6600). Since the push-out
//! floor no Rotary Flow station stands under an overhang, so no kernel
//! test reaches `prove_path`'s plunge refusal end to end any more. This
//! pin judges a radial plunge through a floating facet directly: the
//! guard must refuse it as a plunge, at its spot under the facet.
//! (`rotary_flow_guard.rs` is past 400 lines, so the pin lives here.)
//! The refusal pins of #7169 live here for the same reason: the
//! refusal states the clearance the proof demands and its parts, so a
//! read between the ball radius and that demand no longer reads as a
//! contradiction ("3.1850 mm off the part, inside its 3.175 mm
//! radius").
//!
//! Provenance: our own hand-built facet (the sweep suite's overhang
//! over the first flow station); nothing of vendor binaries.

use super::rotary_flow_guard::{prove_path, prove_within};
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_flow_pass::{TOUCH, boxes_of};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A radial plunge of a 1 mm ball (pose +X, so the centre stands one
/// radius out from the tip) whose centre runs from radius 16 down to
/// `end`.
fn plunge(end: f64) -> Toolpath {
    let m = Move::new(MoveKind::Plunge, p3(15.0, 0.0, 0.0), p3(end - 1.0, 0.0, 0.0), Some(100.0))
        .with_axis([1.0, 0.0, 0.0]);
    Toolpath {
        moves: vec![m],
        ..Toolpath::default()
    }
}

/// The facet floating at radius 13.5 over the station at radius 11.
fn overhang() -> Vec<Triangle> {
    vec![Triangle::new(p3(13.5, -0.5, -0.5), p3(13.5, 0.5, -0.5), p3(13.5, 0.0, 0.5))]
}

#[test]
fn a_radial_plunge_through_an_overhang_is_refused_as_a_plunge() {
    let facets = overhang();
    let boxes = boxes_of(&facets);
    // Control: the same plunge stopped 1.5 mm short of the facet is
    // proved - the refusal below is the facet's, not the move's.
    prove_path("Rotary Flow", &plunge(15.0), &facets, &boxes, 1.0, 0.01)
        .expect("a plunge clear of the facet is proved");
    let e = prove_path("Rotary Flow", &plunge(11.0), &facets, &boxes, 1.0, 0.01)
        .expect_err("a plunge through the overhang is refused");
    let msg = e.to_string();
    assert!(msg.contains("(a plunge)") && msg.contains("sweeps the ball"), "{msg}");
    let at = e.location().expect("the refusal names its spot");
    assert!(
        at.x < 13.5 && at.y.abs() < 0.5 && at.z.abs() < 0.5,
        "the refusal stands at {at:?}, not under the overhang"
    );
}

/// #7472: `prove_within` lets a move come `slack` mm under the ball and
/// no more (Rotary Parallel's ladder passes its tolerance). The plunge
/// stops `depth` mm past touching the facet (centre at 14.5 - depth).
#[test]
fn the_guard_allows_its_slack_under_the_ball_and_no_more() {
    let facets = overhang();
    let boxes = boxes_of(&facets);
    let at = |depth: f64, slack: f64| prove_within("Rotary Parallel", &plunge(14.5 - depth), &facets, &boxes, 1.0, 0.01, slack);
    at(0.0499, 0.05).expect("a plunge 0.0499 mm under the ball is within a 0.05 mm slack");
    let msg = at(0.0501, 0.05).expect_err("a plunge 0.0501 mm under the ball is past a 0.05 mm slack").to_string();
    assert!(msg.contains("(a plunge)") && msg.contains("sweeps the ball"), "{msg}");
    at(0.0499, 0.0).expect_err("with no slack the same plunge is refused");
}

/// A wall plane `y = -off`, wide enough to face every move below.
fn wall(off: f64) -> Vec<Triangle> {
    vec![Triangle::new(
        p3(-50.0, -off, -50.0),
        p3(50.0, -off, -50.0),
        p3(0.0, -off, 50.0),
    )]
}

/// A 1 mm ball plunges under the up pose, then feeds 10 mm along X
/// while its axis turns 40 degrees toward +X. Both ball centres stand
/// at y 0, so the wall `y = -off` stands exactly `off` off the sweep.
fn turning_feed() -> Toolpath {
    let s = 40f64.to_radians();
    let plunge = Move::new(MoveKind::Plunge, p3(0.0, 0.0, 5.0), p3(0.0, 0.0, 0.0), None)
        .with_axis([0.0, 0.0, 1.0]);
    let feed = Move::new(MoveKind::Feed, p3(0.0, 0.0, 0.0), p3(10.0, 0.0, 0.0), Some(100.0))
        .with_axis([s.sin(), 0.0, s.cos()]);
    Toolpath {
        moves: vec![plunge, feed],
        ..Toolpath::default()
    }
}

#[test]
fn a_refusal_between_the_ball_and_the_demand_states_the_demand_and_its_parts() {
    // #7169: the turn adds its drift to the demand, so a sweep that
    // stands more than one ball radius off the part is still refused.
    // The refusal must state that demand and its parts, not only the
    // ball radius that the read clears.
    let r = 1.0;
    let s = 40f64.to_radians();
    let drift = axis_drift([0.0, 0.0, 1.0], [s.sin(), 0.0, s.cos()], r);
    let need = r - TOUCH + drift;
    let off = r + 0.5 * drift; // between the ball radius and the demand
    let facets = wall(off);
    let e = prove_path("Rotary Flow", &turning_feed(), &facets, &boxes_of(&facets), r, 0.01)
        .expect_err("a sweep inside the demanded clearance stays refused");
    let msg = e.to_string();
    for want in [
        "move 2 (a feed move)".to_string(),
        format!("sweeps the ball {off:.4} mm off the part"),
        format!("the proof demands {need:.4} mm"),
        "ball 1.000".to_string(),
        format!("axis turn +{drift:.4}"),
    ] {
        assert!(msg.contains(&want), "the refusal must state `{want}`: {msg}");
    }
    assert!(
        !msg.contains("inside its") && !msg.contains("arc chord") && !msg.contains("pivot"),
        "the refusal states no contradiction and no part this move lacks: {msg}"
    );
}

#[test]
fn the_proof_still_draws_its_line_at_the_demand_not_at_the_ball() {
    // #7169 changes the words only: the same sweep a hair inside the
    // demand is refused, a hair outside it is proved.
    let r = 1.0;
    let s = 40f64.to_radians();
    let need = r - TOUCH + axis_drift([0.0, 0.0, 1.0], [s.sin(), 0.0, s.cos()], r);
    for (off, proved) in [(need - 1e-5, false), (need + 1e-5, true), (r + 1e-3, false)] {
        let facets = wall(off);
        let got = prove_path("Rotary Flow", &turning_feed(), &facets, &boxes_of(&facets), r, 0.01);
        assert_eq!(got.is_ok(), proved, "a wall {off:.6} off, demand {need:.6}: {got:?}");
    }
}

#[test]
fn a_half_turn_pivot_refusal_names_the_pivot_and_the_arc_chord() {
    // A 1 mm ball rides a semicircle in XY while its pose turns from up
    // to down. Four chords: the blend at the half-way joint is
    // degenerate, a half-turn pivot whose whole radius the demand adds.
    let up = Move::new(MoveKind::Plunge, p3(2.0, 0.0, 5.0), p3(2.0, 0.0, 0.0), None)
        .with_axis([0.0, 0.0, 1.0]);
    let arc = Move::new(MoveKind::Feed, p3(2.0, 0.0, 0.0), p3(0.0, 0.0, 0.0), Some(100.0))
        .with_arc(Point2::new(1.0, 0.0), true)
        .attach_axis(Some([0.0, 0.0, -1.0]));
    assert_eq!(arc.segments3(0.08).len(), 4, "the pin needs a joint at the half-turn");
    let path = Toolpath {
        moves: vec![up, arc],
        ..Toolpath::default()
    };
    // A wall x = -1.5: more than one radius off every chord, less than
    // the pivot's demand off the last ones.
    let facets = vec![Triangle::new(
        p3(-1.5, -50.0, -50.0),
        p3(-1.5, 50.0, -50.0),
        p3(-1.5, 0.0, 50.0),
    )];
    let e = prove_path("Rotary Flow", &path, &facets, &boxes_of(&facets), 1.0, 0.08)
        .expect_err("a pivot inside its demand is refused");
    let msg = e.to_string();
    for want in ["move 2 (a feed move)", "the proof demands", "ball 1.000", "arc chord +0.0", "half-turn pivot +1.000"] {
        assert!(msg.contains(want), "the refusal must state `{want}`: {msg}");
    }
}
