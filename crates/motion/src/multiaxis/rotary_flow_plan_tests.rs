//! Unit pins of the pattern memo (#7573): two kernel calls that differ
//! only in their level's air hand on one pattern and give the programs
//! the kernel plans without the memo, bit for bit; a call in a frame
//! the memo has not seen (a lateral shift) plans its own pattern, and so
//! does a call with another chord budget or ball, which no ladder varies
//! between its levels but the key still reads. The fixture is local and
//! small: a round bar of radius 10 about world Z in a blank of radius 11.

use std::cell::Cell;

use super::*;
use super::super::rotary_flow::{flow_core, RotaryFlowParams, RotaryLinkStyle};
use super::super::rotary_ladder::AirSpec;
use super::super::tilt::AxisControl;
use crate::cl::Toolpath;
use crate::tools::{Tool, ToolKind};

const TAU: f64 = std::f64::consts::TAU;

fn gp(r: f64, th: f64, z: f64) -> Point3 {
    Point3::new(r * th.cos(), r * th.sin(), z)
}

/// An open `n`-gon prism of corner radius `r` from `z0` to `z1`.
fn prism(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let at = |k: usize| TAU * k as f64 / n as f64;
    (0..n)
        .flat_map(|k| {
            let (a0, a1, b0, b1) = (gp(r, at(k), z0), gp(r, at(k), z1), gp(r, at(k + 1), z0), gp(r, at(k + 1), z1));
            [Triangle::new(a0, b0, b1), Triangle::new(a0, b1, a1)]
        })
        .collect()
}

/// A closed ring on the prism's corners at `z`.
fn ring(n: usize, r: f64, z: f64) -> Vec<Point3> {
    (0..=n).map(|k| gp(r, TAU * (k % n) as f64 / n as f64, z)).collect()
}

fn ball(d: f64) -> Tool {
    Tool {
        kind: ToolKind::BallNose,
        diameter: d,
        corner_r: d * 0.5,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 30.0,
        shank_d: d,
        shank_len: 30.0,
        holder_d: 20.0,
        holder_len: 20.0,
        material_group: "aluminum".into(),
        center_cutting: true,
        rpm: 10_000.0,
        feed: 500.0,
        tool_material: None,
        flutes: None,
        orientation: None,
        catalog: camcraft_tools::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

fn params(tool: &Tool, shift: f64, tolerance: f64) -> RotaryFlowParams<'_> {
    RotaryFlowParams {
        tool,
        stepover: Some(1.0),
        tolerance,
        clearance: 16.0,
        retract: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: shift,
        pass_lead: Default::default(),
        lean_about_axis: false,
    }
}

/// The numbers of one kernel call that a stepdown ladder never varies
/// between its levels: the tolerance (its chord budget is
/// `min(0.01, tolerance)`) and the ball's diameter.
#[derive(Clone, Copy)]
struct Fixed {
    tolerance: f64,
    ball_d: f64,
}

const FIXED: Fixed = Fixed { tolerance: 0.05, ball_d: 4.0 };

/// One kernel call on the bar's band between the rings at `rings`:
/// held outside `floor` (with the stock test against the blank),
/// `shift` to the side, through `memo`.
fn band_level(rings: &[f64], floor: Option<f64>, shift: f64, memo: Option<&PatternMemo>) -> Toolpath {
    call(rings, floor, shift, FIXED, memo)
}

fn call(rings: &[f64], floor: Option<f64>, shift: f64, f: Fixed, memo: Option<&PatternMemo>) -> Toolpath {
    let (part, blank, t) = (prism(48, 10.0, -6.0, 6.0), prism(48, 11.0, -7.0, 7.0), ball(f.ball_d));
    let chains: Vec<Vec<Point3>> = rings.iter().map(|&z| ring(48, 10.0, z)).collect();
    let ax = Axis { origin: Point3::ZERO, dir: Point3::new(0.0, 0.0, 1.0) };
    let quiet = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let skipped = Cell::new(0usize);
    let air = AirSpec::cylinder(11.0, f.ball_d * 0.5, floor, None, &skipped);
    flow_core(&chains, &part, Some(&blank), &ax, &params(&t, shift, f.tolerance), &quiet, Some(air), (memo, 0.0))
        .expect("the bar plans")
        .expect("the level meets stock")
}

fn level(floor: Option<f64>, shift: f64, memo: Option<&PatternMemo>) -> Toolpath {
    band_level(&[-2.0, 2.0], floor, shift, memo)
}

fn same(a: &Toolpath, b: &Toolpath) -> bool {
    format!("{:?}{:?}", a.moves, a.notes) == format!("{:?}{:?}", b.moves, b.notes)
}

#[test]
fn levels_that_differ_only_in_their_air_share_one_pattern() {
    let memo = PatternMemo::default();
    for floor in [Some(10.5), Some(10.2), None] {
        let held = level(floor, 0.0, Some(&memo));
        assert!(same(&held, &level(floor, 0.0, None)), "the level held outside {floor:?} is its own plan, move for move");
    }
    assert_eq!(memo.plans(), 1, "three levels of one band plan one pattern");
}

#[test]
fn a_frame_the_memo_has_not_seen_plans_its_own_pattern() {
    let memo = PatternMemo::default();
    let _ = level(Some(10.5), 0.0, Some(&memo));
    let shifted = level(Some(10.5), 0.4, Some(&memo));
    assert_eq!(memo.plans(), 2, "a shifted frame is a second pattern");
    assert!(same(&shifted, &level(Some(10.5), 0.4, None)), "the shifted level is its own plan, never the unshifted one");
}

#[test]
fn each_band_keeps_its_own_pattern() {
    // Three bands of one width: the second and the third cut the same
    // pass range of the same count, so only the band tells them apart.
    let memo = PatternMemo::default();
    let rings = [-3.0, -1.0, 1.0, 3.0];
    for floor in [Some(10.5), None] {
        let held = band_level(&rings, floor, 0.0, Some(&memo));
        assert!(same(&held, &band_level(&rings, floor, 0.0, None)), "three bands held outside {floor:?}: each its own plan");
    }
    assert_eq!(memo.plans(), 3, "three bands, one pattern each");
}

/// Two calls through one memo that differ only in `second`'s fixed
/// numbers: two patterns, and the second program is its own plan.
fn second_fixed_plans_its_own(second: Fixed) {
    let memo = PatternMemo::default();
    let _ = call(&[-2.0, 2.0], Some(10.5), 0.0, FIXED, Some(&memo));
    let other = call(&[-2.0, 2.0], Some(10.5), 0.0, second, Some(&memo));
    assert_eq!(memo.plans(), 2, "a key that differs only in a fixed number is a second pattern");
    assert!(same(&other, &call(&[-2.0, 2.0], Some(10.5), 0.0, second, None)), "the second call is its own plan");
}

#[test]
fn a_chord_budget_the_memo_has_not_seen_plans_its_own_pattern() {
    // A ladder never changes its tolerance between levels; the key
    // still tells two chord budgets apart (0.01 against 0.005).
    second_fixed_plans_its_own(Fixed { tolerance: 0.005, ..FIXED });
}

#[test]
fn a_ball_the_memo_has_not_seen_plans_its_own_pattern() {
    // A ladder never changes its ball between levels; the key still
    // tells a d4 ball from a d3 one.
    second_fixed_plans_its_own(Fixed { ball_d: 3.0, ..FIXED });
}
