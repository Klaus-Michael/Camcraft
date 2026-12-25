//! Moves at the edges (#4597 stage 2 review): a start or end next to the pole, axes just off the
//! pole, hostile input, a start pose that does not match the move, the turn axis out of travel
//! at the end, a pole pass on a head/table chain, and zero offsets with mixed signs.

use camcraft_post::kinematics::{
    orient_candidates, tool_axis_in_part, ChainPose, ChainSolver, KinematicsError, MoveInput, MoveLimits, Side,
};
use camcraft_post::machine::RotarySignConvention;

use super::{bc_table, chain, deg_close, rot, spec, unit_from_polar};

fn limits() -> MoveLimits {
    MoveLimits { pole_tol_deg: 0.01, pole_cone_deg: 2.0, rate_deg_min: [Some(3600.0), Some(3600.0)] }
}

fn mv(from_axis: [f64; 3], to_axis: [f64; 3], tip_length: f64, feed: f64) -> MoveInput {
    MoveInput { index: 3, to_tip: [0.0; 3], from_axis, to_axis, tip_length, feed: Some(feed), tool_length: 0.0 }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

/// Start at polar 0.001 (azimuth 45): the start pose is (B −0.001, C −45). The move tilts to
/// polar 30 at azimuth 0, where the near branch is (B −30, C 0): C must turn +45 near the
/// start, which is beside the pole. Slowly (100 mm at 100 mm/min, 45 deg/min) it passes with
/// end (−30, 0). Fast (1 mm at 1000 mm/min: 45 / 0.001 = 45000 deg/min) it is refused.
#[test]
fn a_move_that_starts_beside_the_pole_keeps_its_branch_and_checks_the_rate() {
    let (u0, u1) = (unit_from_polar(0.001, 45.0), unit_from_polar(30.0, 0.0));
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    assert!((s.angles[0] + 0.001).abs() < 1e-9 && deg_close(s.angles[1], -45.0), "{s:?}");
    let sol = sv.solve_move(&s, &mv(u0, u1, 100.0, 100.0), &limits()).expect("slow move");
    assert!((sol.end.angles[0] + 30.0).abs() < 1e-7 && sol.end.angles[1].abs() < 1e-7, "{sol:?}");
    assert!((sol.turn_delta - 45.0).abs() < 1e-7, "{sol:?}");
    let err = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits());
    assert!(matches!(err, Err(KinematicsError::PoleRate { ref axis, .. }) if axis == "C"), "{err:?}");
}

/// From (B −30, C 0) at polar 30 azimuth 0 to polar 0.001 at azimuth 90: the near branch ends at
/// (B −0.001, C −90), a C turn of −90 beside the pole. Fast (90000 deg/min) it is refused; slow
/// it passes.
#[test]
fn a_move_that_ends_beside_the_pole_checks_the_rate() {
    let (u0, u1) = (unit_from_polar(30.0, 0.0), unit_from_polar(0.001, 90.0));
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    let err = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits());
    assert!(matches!(err, Err(KinematicsError::PoleRate { ref axis, .. }) if axis == "C"), "{err:?}");
    let sol = sv.solve_move(&s, &mv(u0, u1, 100.0, 100.0), &limits()).expect("slow move");
    assert!((sol.end.angles[0] + 0.001).abs() < 1e-7 && (sol.end.angles[1] + 90.0).abs() < 1e-7, "{sol:?}");
}

/// Axes between 1e-9 and 1e-6 rad from the pole are outside `pole_sin_tol` (1e-9) and have two
/// solutions, (−t, −a) and (t, 180 − a), like any other axis. The tilt is compared within
/// 1e-7 deg: γ² of subproblem 2 is a difference of numbers near 1, so its root carries an
/// absolute rounding error near 1e-10 rad this close to the pole.
#[test]
fn axes_just_off_the_pole_are_solved() {
    let c = chain(&bc_table());
    for polar in [1e-5, 3e-5, 1e-4] {
        let got = orient_candidates(&c, unit_from_polar(polar, 30.0), 0.0).expect("reachable");
        assert_eq!(got.len(), 2, "polar {polar}: {got:?}");
        for (b, cc) in [(-polar, -30.0), (polar, 150.0)] {
            assert!(
                got.iter().any(|k| (k.phi[0].to_degrees() - b).abs() < 1e-7 && deg_close(k.phi[1].to_degrees(), cc)),
                "polar {polar}: missing ({b}, {cc}) in {got:?}"
            );
        }
    }
}

/// With `pole_sin_tol` 1e-4 rad, an end at polar 0.003 deg (5.2e-5 rad) is at the pole: C keeps
/// its value (0) and B ends within the pole tolerance of 0.
#[test]
fn a_move_that_ends_inside_the_pole_tolerance_holds_the_turn() {
    let mut sp = bc_table();
    sp.pole_sin_tol = 1e-4;
    let (u0, u1) = (unit_from_polar(30.0, 0.0), unit_from_polar(0.003, 0.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    let sol = sv.solve_move(&s, &mv(u0, u1, 100.0, 100.0), &limits()).expect("move");
    assert!(sol.end.angles[0].abs() < 0.01 && sol.end.angles[1].abs() < 1e-7, "{sol:?}");
}

#[test]
fn hostile_move_input_is_refused() {
    let (u0, u1) = (unit_from_polar(30.0, 0.0), unit_from_polar(35.0, 0.0));
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    let mut m = mv(u0, u1, 5.0, 500.0);
    m.to_tip = [f64::NAN, 0.0, 0.0];
    assert!(sv.solve_move(&s, &m, &limits()).is_err(), "NaN tip");
    let mut m = mv(u0, u1, 5.0, f64::NAN);
    m.feed = Some(f64::NAN);
    assert!(sv.solve_move(&s, &m, &limits()).is_err(), "NaN feed");
    let mut m = mv(u0, u1, f64::INFINITY, 500.0);
    m.tool_length = -1.0;
    assert!(sv.solve_move(&s, &m, &limits()).is_err(), "bad lengths");
    let lim = MoveLimits { pole_tol_deg: f64::NAN, pole_cone_deg: f64::NAN, rate_deg_min: [Some(f64::NAN), None] };
    assert!(sv.solve_move(&s, &mv(u0, u1, 5.0, 500.0), &lim).is_err(), "NaN limits");
    let bad = ChainPose { xyz: [0.0; 3], angles: [f64::NAN, 0.0], at_pole: false };
    assert!(sv.solve_move(&bad, &mv(u0, u1, 5.0, 500.0), &limits()).is_err(), "NaN start");
}

/// The start pose (B −30, C 0) has the tool axis at polar 30; a move that states polar 40 as its
/// start does not begin at that pose.
#[test]
fn a_start_pose_that_does_not_match_the_move_is_refused() {
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = sv.solve_pose([0.0; 3], unit_from_polar(30.0, 0.0), 0.0).expect("start");
    let err = sv.solve_move(&s, &mv(unit_from_polar(40.0, 0.0), unit_from_polar(45.0, 0.0), 5.0, 500.0), &limits());
    assert!(matches!(err, Err(KinematicsError::SegmentShape { .. })), "{err:?}");
}

/// At the pole C is free. With C travel ±10 and a held 50 from the modal pose, the pose takes the
/// nearest C inside travel, 10. A negative tool length is refused as invalid, not as non-finite.
#[test]
fn the_pole_hold_stays_inside_turn_travel_and_tool_length_is_checked() {
    let mut sp = bc_table();
    sp.rotaries[1].travel = Some((-10.0, 10.0));
    let mut sv = ChainSolver::new(chain(&sp));
    sv.set_modal([0.0, 50.0]);
    let p = sv.solve_pose([0.0; 3], [0.0, 0.0, 1.0], 0.0).expect("pole pose");
    assert!(p.at_pole && (p.angles[1] - 10.0).abs() < 1e-9, "{p:?}");
    let err = sv.solve_pose([0.0; 3], [0.0, 0.0, 1.0], -1.0);
    assert!(matches!(err, Err(KinematicsError::InvalidConfig { .. })), "{err:?}");
}

/// C travel ±60: from (B −30, C 0) to polar 30 at azimuth −90 the near branch ends at C = +90
/// (C = −azimuth), outside travel at the end of the move.
#[test]
fn the_turn_axis_out_of_travel_at_the_end_is_refused() {
    let mut sp = bc_table();
    sp.rotaries[1].travel = Some((-60.0, 60.0));
    let (u0, u1) = (unit_from_polar(30.0, 0.0), unit_from_polar(30.0, -90.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    let err = sv.solve_move(&s, &mv(u0, u1, 100.0, 100.0), &limits());
    match err {
        Err(KinematicsError::InteriorTravel { ref axis, needs, .. }) => {
            assert_eq!(axis, "C");
            assert!((needs - 90.0).abs() < 1e-7, "{needs}");
        }
        other => panic!("expected InteriorTravel on C, got {other:?}"),
    }
}

/// Head/table (B head, C table): the same off-pole sweep as the B/C pole-rate test. C is still
/// `−azimuth` on the branch (B t, C −a), so it turns by −(180 − 2ε) and is refused at speed.
#[test]
fn head_table_pass_near_the_pole_is_refused_at_speed() {
    let c = chain(&spec(vec![
        rot("B", Side::Head, [0.0, 1.0, 0.0], [0.0; 3], Some((-120.0, 120.0))),
        rot("C", Side::Table, [0.0, 0.0, 1.0], [0.0; 3], None),
    ]));
    let (s10, c10) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let y = c10 * 1f64.to_radians().tan();
    let (u0, u1) = (unit([s10, y, c10]), unit([-s10, y, c10]));
    let mut sv = ChainSolver::new(c);
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    let err = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits());
    assert!(matches!(err, Err(KinematicsError::PoleRate { ref axis, .. }) if axis == "C"), "{err:?}");
}

/// B `tool_rh` with zero offset 5, C `table_rh` with zero offset 10. The start branch is
/// physical (B −10, C 0): commands B = 5 − (−10) = 15, C = 10. Through the pole the physical
/// end is (B 10, C 0): commands B = 5 − 10 = −5, C = 10.
#[test]
fn zero_offsets_and_mixed_signs_inside_a_move() {
    let mut sp = bc_table();
    sp.rotaries[0].sign = Some(RotarySignConvention::ToolRh);
    sp.rotaries[0].zero_offset_deg = 5.0;
    sp.rotaries[1].zero_offset_deg = 10.0;
    let (u0, u1) = (unit_from_polar(10.0, 0.0), unit_from_polar(10.0, 180.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let s = sv.solve_pose([0.0; 3], u0, 0.0).expect("start");
    assert!((s.angles[0] - 15.0).abs() < 1e-7 && (s.angles[1] - 10.0).abs() < 1e-7, "{s:?}");
    let sol = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits()).expect("through the pole");
    assert!((sol.end.angles[0] + 5.0).abs() < 1e-7 && (sol.end.angles[1] - 10.0).abs() < 1e-7, "{sol:?}");
}

/// Beside the pole the turn is held, and the tilt must be solved for the held turn. C travel is
/// (170, 190) with no modal pose, so the hold 0 is outside travel and the held C is 170. The tool
/// axis is at polar ρ with sin ρ = 0.9e-3 (under `pole_sin_tol` 1e-3), azimuth 0. With the tilt
/// solved for C 170, `c = Rz(170) u` has y = sin ρ sin 170, and B rotates the rest onto z: the
/// posed axis is sin ρ · sin 170 ≈ 0.17 ρ off u. With the tilt solved for C 0 (exact, B = −ρ) and
/// C then moved to 170, the posed axis is u turned 170 deg about z: 2 sin ρ sin 85 ≈ 1.99 ρ off,
/// twice the pole tolerance.
#[test]
fn beside_the_pole_the_tilt_is_solved_for_the_held_turn_inside_travel() {
    let mut sp = bc_table();
    sp.rotaries[1].travel = Some((170.0, 190.0));
    sp.pole_sin_tol = 1e-3;
    let rho = 0.9e-3f64.asin();
    let u = unit_from_polar(rho.to_degrees(), 0.0);
    let mut sv = ChainSolver::new(chain(&sp));
    let p = sv.solve_pose([0.0; 3], u, 0.0).expect("pose beside the pole");
    assert!(p.at_pole && (p.angles[1] - 170.0).abs() < 1e-9, "{p:?}");
    let got = tool_axis_in_part(&chain(&sp), [p.angles[0].to_radians(), p.angles[1].to_radians()]);
    let off = (got[0] * u[0] + got[1] * u[1] + got[2] * u[2]).clamp(-1.0, 1.0).acos();
    assert!(off <= rho, "the posed axis is {off} rad off, more than the pole tolerance {rho} rad: {p:?}");
}

/// A tilted spindle and target, both [0, 0.0009, sqrt(1 - 0.0009²)], on the B/C table with
/// `pole_sin_tol` 1e-3 (review of #5879). With C travel (170, 360) and B travel (0.005, 0.015)
/// the held C is 170, and B turns about Y, so it cannot correct the miss along Y: the best B
/// (about 0.009) leaves the axis about 1.79e-3 rad off, above asin(1e-3). The pose is refused by
/// name. The control has no C travel: C holds 0 and the pose is exact.
#[test]
fn a_held_turn_whose_tool_axis_misses_the_pole_tolerance_is_refused() {
    let s = [0.0, 0.0009, (1.0 - 0.0009f64 * 0.0009).sqrt()];
    let mut sp = bc_table();
    sp.spindle_axis = s;
    sp.pole_sin_tol = 1e-3;
    let mut sv = ChainSolver::new(chain(&sp));
    let p = sv.solve_pose([0.0; 3], s, 0.0).expect("C holds 0 inside unlimited travel");
    let got = sv.forward(&p, 0.0).1;
    let off = (got[0] * s[0] + got[1] * s[1] + got[2] * s[2]).clamp(-1.0, 1.0).acos();
    assert!(off <= 1e-7, "control {off} rad off: {p:?}");

    sp.rotaries[0].travel = Some((0.005, 0.015));
    sp.rotaries[1].travel = Some((170.0, 360.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let err = sv.solve_pose([0.0; 3], s, 0.0);
    let Err(KinematicsError::UnreachableOrientation { axis_name, reason }) = err else {
        panic!("a pose off the pole tolerance must be refused, got {err:?}");
    };
    assert!(axis_name == "C" && reason.contains("pole tolerance"), "{axis_name}: {reason}");
    assert_eq!(sv.modal(), None, "a refused pose must not become the modal pose");
}
