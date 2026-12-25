//! Unit tests of the Slot Undercut's reach law (#8135): both sides of the
//! limit for each head, read from the passes that were built.
//!
//! Gate map: `camcraft_motion::machining2d::undercut_reach`.

use super::super::{UndercutParams, undercut, undercut_in_material};
use super::undercut_step_limit;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use camcraft_tools::tools::{Tool, ToolKind};
use camcraft_tools::undercut::{Undercut, cutter};

const A: Point2 = Point2 { x: -30.0, y: 0.0 };
const B: Point2 = Point2 { x: 30.0, y: 0.0 };

fn params(cutter: Undercut, width: f64, stepover: f64) -> UndercutParams {
    UndercutParams {
        cutter,
        width,
        bulge: 0.0,
        run_in: 15.0,
        neck_slot: 0.0,
        clearance_z: 30.0,
        retract_z: Some(25.0),
        bottom_z: 8.0,
        stepover,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
    }
}

fn head(kind: ToolKind, d: f64, h: f64, angle: f64, corner_r: f64) -> Undercut {
    Undercut::of(&Tool { corner_r, ..cutter(kind, d, h, d * 0.4, 30.0, angle) }).expect("a sound cutter")
}

/// The width (mm) of the slot's cross-section at height `s` that no pass
/// of the built path cuts, read mid-slot from the posted pass offsets.
fn uncut(path: &Toolpath, p: &UndercutParams, s: f64) -> f64 {
    let rho = p.cutter.rho(s);
    let half = p.width * 0.5 - p.cutter.r + rho;
    let ys: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.y - m.to.y).abs() < 1e-9 && (m.to.x - m.from.x).abs() > 59.0)
        .map(|m| m.from.y)
        .collect();
    let n = 8000;
    let bare = (0..n)
        .map(|i| -half + 2.0 * half * (f64::from(i) + 0.5) / f64::from(n))
        .filter(|y| ys.iter().all(|c| (y - c).abs() > rho))
        .count();
    2.0 * half * bare as f64 / f64::from(n)
}

#[test]
fn the_issue_t_slot_is_refused_past_its_head_and_clears_at_it() {
    let c = head(ToolKind::TSlot, 10.0, 6.0, 0.0, 0.0);
    for step in [10.001, 12.0, 15.0, 40.0] {
        let why = undercut(A, B, &params(c, 40.0, step)).expect_err("strips").to_string();
        assert!(why.contains(&format!("stepover {step:.3} mm")) && why.contains("at most 10.000 mm"), "{why}");
    }
    for step in [3.0, 10.0] {
        let p = params(c, 40.0, step);
        let t = undercut(A, B, &p).expect("clears");
        assert!(uncut(&t, &p, 3.0) < 1e-9 && t.notes.is_empty(), "{step}");
    }
}

#[test]
fn a_rounded_disc_is_held_to_its_flat_at_the_floor() {
    // #8135 rework: a D10 head with a 1 mm corner radius cuts 8 mm at
    // the floor; stepovers 9 and 10 used to generate with strips there.
    let c = head(ToolKind::TSlot, 10.0, 6.0, 0.0, 1.0);
    assert!((undercut_step_limit(&c, None) - 8.0).abs() < 1e-9, "limit");
    for step in [9.0, 10.0] {
        let why = undercut(A, B, &params(c, 40.0, step)).expect_err("strips on the floor").to_string();
        assert!(why.contains(&format!("stepover {step:.3} mm")) && why.contains("at most 8.000 mm"), "{why}");
    }
    // At the flat the two passes meet: it clears and names no ridge.
    let p = params(c, 40.0, 8.0);
    assert!(undercut(A, B, &p).expect("clears at the flat").notes.is_empty());
    // A keyseat reads the same flat.
    let k = head(ToolKind::Keyseat, 10.0, 6.0, 0.0, 1.5);
    assert!((undercut_step_limit(&k, None) - 7.0).abs() < 1e-9);
    // A corner radius past the head radius holds the limit at zero and
    // refuses by name; a negative one reads as no radius at all.
    let big = head(ToolKind::TSlot, 10.0, 6.0, 0.0, 12.0);
    assert!(undercut_step_limit(&big, None).abs() < 1e-9);
    let why = undercut(A, B, &params(big, 40.0, 1.0)).expect_err("no flat").to_string();
    assert!(why.contains("no flat"), "{why}");
    let neg = head(ToolKind::TSlot, 10.0, 6.0, 0.0, -1.0);
    assert!((undercut_step_limit(&neg, None) - 10.0).abs() < 1e-9);
}

#[test]
fn a_slot_too_narrow_for_a_strip_takes_any_stepover() {
    // The passes shift 5 mm at most, half the 10 mm head.
    let c = head(ToolKind::Keyseat, 10.0, 3.0, 0.0, 0.0);
    let p = params(c, 20.0, 40.0);
    assert!(uncut(&undercut(A, B, &p).expect("no strip can stand"), &p, 1.0) < 1e-9);
    // Shift 10 mm: the last slot that one step to the wall clears.
    assert!(undercut(A, B, &params(c, 30.0, 40.0)).is_ok());
    assert!(undercut(A, B, &params(c, 30.1, 40.0)).is_err());
}

#[test]
fn a_dovetail_is_held_to_the_narrow_end_of_its_head() {
    let c = head(ToolKind::Dovetail, 20.0, 5.0, 60.0, 0.0);
    let limit = undercut_step_limit(&c, None);
    assert!((limit - 2.0 * (10.0 - 5.0 / 60f64.to_radians().tan())).abs() < 1e-9, "{limit}");
    let p = params(c, 60.0, limit);
    let t = undercut(A, B, &p).expect("the narrow ends meet");
    assert!([0.0, 2.5, 5.0].iter().all(|s| uncut(&t, &p, *s) < 0.02));
    let why = undercut(A, B, &params(c, 60.0, 15.0)).expect_err("wedges under the roof").to_string();
    assert!(why.contains("at most 14.226 mm") && why.contains("narrow end"), "{why}");
    // Material only 2 mm deep never meets the narrow end.
    assert!(undercut_in_material(A, B, &params(c, 60.0, 15.0), c.neck_r, Some(2.0)).is_ok());
    assert!(undercut_in_material(A, B, &params(c, 60.0, 18.0), c.neck_r, Some(2.0)).is_err());
}

#[test]
fn a_rounded_dovetail_is_held_to_its_flat_when_that_is_narrower() {
    let c = head(ToolKind::Dovetail, 20.0, 6.0, 80.0, 2.0);
    assert!((undercut_step_limit(&c, None) - 16.0).abs() < 1e-9);
    assert!(undercut(A, B, &params(c, 60.0, 16.0)).is_ok());
    assert!(undercut(A, B, &params(c, 60.0, 17.0)).is_err());
}

#[test]
fn a_ball_is_refused_past_its_diameter_and_its_ridges_are_named() {
    let c = head(ToolKind::Lollipop, 10.0, 5.0, 0.0, 0.0);
    let p = params(c, 40.0, 10.0);
    let t = undercut(A, B, &p).expect("the balls meet at the equator");
    assert!(uncut(&t, &p, 5.0) < 1e-9);
    assert!(t.notes.iter().any(|n| n.contains("ridges up to 5.000 mm")), "{:?}", t.notes);
    let why = undercut(A, B, &params(c, 40.0, 12.0)).expect_err("strips").to_string();
    assert!(why.contains("at most 10.000 mm"), "{why}");
    // 1 mm of material over the floor: the ball is 6 mm wide there.
    assert!(undercut_in_material(A, B, &params(c, 40.0, 6.0), c.neck_r, Some(1.0)).is_ok());
    assert!(undercut_in_material(A, B, &params(c, 40.0, 6.1), c.neck_r, Some(1.0)).is_err());
    // Low ridges are normal for a ball, and one pass leaves none.
    assert!(undercut(A, B, &params(c, 40.0, 3.0)).expect("low ridges").notes.is_empty());
    assert!(undercut(A, B, &params(c, 10.0, 3.0)).expect("one pass").notes.is_empty());
}
