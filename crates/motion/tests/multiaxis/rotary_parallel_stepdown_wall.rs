//! #7472: a level that would back the ball out along its radial into a
//! wall beside it is refused by name. A keyway along a round bar: a ball
//! near the keyway's side, held outside a floor above the keyway's
//! bottom, moves out along the line from the axis, which leans toward
//! that side, and would come into it. The bar alone, with the same
//! ladder, plans. One level (nothing held) plunges into that side; the
//! whole-program guard refuses it.
//!
//! Provenance: our own fixture.

use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::axis::Axis;
use camcraft_motion::multiaxis::{rotary_parallel_ladder, AxisControl, Ladder, ParallelJob, RadialHeights};

const RHO: f64 = 6.0;
const HALF: f64 = 2.5;
const FLOOR: f64 = 1.5;
const LEN: f64 = 4.0;

/// The bar's cross-section (y, z), counter-clockwise: down the keyway's
/// right side, across its bottom, up its left side, then round the bar.
fn section(keyway: bool) -> Vec<(f64, f64)> {
    let n = 96;
    if !keyway {
        return (0..n).map(|j| (std::f64::consts::TAU * j as f64 / n as f64).sin_cos()).map(|(s, c)| (RHO * c, RHO * s)).collect();
    }
    let top = (RHO * RHO - HALF * HALF).sqrt();
    let (a0, a1) = (top.atan2(-HALF), top.atan2(HALF) + std::f64::consts::TAU);
    let mut out = vec![(HALF, top), (HALF, FLOOR), (-HALF, FLOOR), (-HALF, top)];
    for j in 1..n {
        let (s, c) = (a0 + (a1 - a0) * j as f64 / n as f64).sin_cos();
        out.push((RHO * c, RHO * s));
    }
    out
}

/// The section swept along +x from 0 to `LEN`, its ends capped by fans
/// from the axis (the keyway's ends by three triangles under it).
pub(super) fn bar(keyway: bool) -> Vec<Triangle> {
    let s = section(keyway);
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::new();
    for i in 0..s.len() {
        let (p, q) = (s[i], s[(i + 1) % s.len()]);
        t.push(Triangle::new(at(0.0, p), at(LEN, p), at(LEN, q)));
        t.push(Triangle::new(at(0.0, p), at(LEN, q), at(0.0, q)));
        for x in [0.0, LEN] {
            t.push(Triangle::new(at(x, (0.0, 0.0)), at(x, p), at(x, q)));
        }
    }
    t
}

pub(super) fn blank() -> Vec<Triangle> {
    let r = 8.0;
    let n = 48;
    let pt = |j: usize, x: f64| {
        let (s, c) = (std::f64::consts::TAU * j as f64 / n as f64).sin_cos();
        Point3::new(x, r * c, r * s)
    };
    let mut t = Vec::new();
    for j in 0..n {
        t.push(Triangle::new(pt(j, 0.0), pt(j + 1, 0.0), pt(j + 1, LEN)));
        t.push(Triangle::new(pt(j, 0.0), pt(j + 1, LEN), pt(j, LEN)));
    }
    t
}

pub(super) fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(0.2),
        tool_diameter: 4.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 7.0,
        bottom_z: -7.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

#[test]
fn a_level_held_into_a_keyways_side_is_refused_by_name() {
    let (p, c, stock) = (finish(), AxisControl::default(), blank());
    let ax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
    let l = Ladder { stepdown: 1.0, max_passes: None };
    let run = |keyway: bool| {
        let facets = bar(keyway);
        let job = ParallelJob { facets: &facets, stock: Some(&stock), picked: None, ax, p: &p, c: &c, radial: RadialHeights::default(), leave: 0.0, avoid: None };
        rotary_parallel_ladder(&job, &l)
    };
    let plain = run(false).expect("the round bar roughs in levels");
    assert!(plain.moves.len() > 100, "{} moves", plain.moves.len());
    match run(true) {
        Err(GenError::Invalid(m)) | Err(GenError::At { msg: m, .. }) => assert!(
            m.starts_with("Rotary Parallel: the level held outside ") && m.contains("cannot back out along the radius at"),
            "{m}"
        ),
        other => panic!("the keyway's side refuses the level by name, not {:?}", other.map(|p| p.moves.len())),
    }
}

/// The whole-program guard (`prove_within` in `rotary_parallel_ladder`)
/// is the only check a one-level ladder's plunges meet: no level is held
/// (the plan is the last level), so `Plan::proved` reads nothing. A
/// stepdown deeper than the stock makes one level; the plunge into a
/// pass beside the keyway's side runs down the radial, which leans into
/// that side, and the guard refuses it by its own message. Removing the
/// guard, or widening its slack past the 0.17 mm the plunge comes into
/// the side, plans this program.
#[test]
fn a_one_level_plunge_into_a_keyways_side_is_refused_by_the_program_guard() {
    let (p, c, stock) = (finish(), AxisControl::default(), blank());
    let ax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
    let l = Ladder { stepdown: 10.0, max_passes: None };
    let facets = bar(true);
    let job = ParallelJob { facets: &facets, stock: Some(&stock), picked: None, ax, p: &p, c: &c, radial: RadialHeights::default(), leave: 0.0, avoid: None };
    match rotary_parallel_ladder(&job, &l) {
        Err(GenError::Invalid(m)) | Err(GenError::At { msg: m, .. }) => assert!(
            m.starts_with("Rotary Parallel: move ") && m.contains("(a plunge) sweeps the ball") && m.contains("the proof demands") && m.contains("(ball 2.000)"),
            "{m}"
        ),
        other => panic!("the plunge into the keyway's side is refused by the guard, not {:?}", other.map(|p| p.moves.len())),
    }
}
