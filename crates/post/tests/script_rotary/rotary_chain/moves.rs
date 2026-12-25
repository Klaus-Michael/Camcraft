//! Moves (#4597 stage 2): the continuous joint curve, a pass through the pole, the pole-rate
//! refusal, interior travel, branch changes and the non-orthogonal limit.

use camcraft_post::kinematics::{ChainPose, ChainSolver, KinematicsError, MoveInput, MoveLimits, Side};

use super::{bc_table, chain, deg_close, rot, spec, unit_from_polar};

fn limits(c_rate: f64) -> MoveLimits {
    MoveLimits { pole_tol_deg: 0.01, pole_cone_deg: 2.0, rate_deg_min: [Some(3600.0), Some(c_rate)] }
}

fn mv(from_axis: [f64; 3], to_axis: [f64; 3], tip_length: f64, feed: f64) -> MoveInput {
    MoveInput { index: 7, to_tip: [0.0; 3], from_axis, to_axis, tip_length, feed: Some(feed), tool_length: 0.0 }
}

fn start(sv: &mut ChainSolver, u: [f64; 3]) -> ChainPose {
    sv.solve_pose([0.0; 3], u, 0.0).expect("start pose")
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

/// B/C table, the tool axis sweeps in the XZ plane from polar 10 at azimuth 0 to polar 10 at
/// azimuth 180, through the pole. Start branch (B −10, C 0). The continuous curve turns B
/// through 0 to +10 with C held: at azimuth 180, polar 10, the branch (B 10, C 0) exists
/// (B = t, C = 180 − 180). Not the C half-turn of the other branch.
#[test]
fn an_arc_through_the_pole_turns_the_tilt_through_zero_and_holds_c() {
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let (u0, u1) = (unit_from_polar(10.0, 0.0), unit_from_polar(10.0, 180.0));
    let s = start(&mut sv, u0);
    assert!(deg_close(s.angles[0], -10.0) && deg_close(s.angles[1], 0.0), "{s:?}");
    let sol = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits(3600.0)).expect("passes");
    assert!(sol.through_pole, "{sol:?}");
    assert!((sol.end.angles[0] - 10.0).abs() < 1e-7 && sol.end.angles[1].abs() < 1e-7, "{sol:?}");
    assert!((sol.tilt_range.0 + 10.0).abs() < 1e-7 && (sol.tilt_range.1 - 10.0).abs() < 1e-7, "{sol:?}");
}

/// The same sweep lifted off the pole by y = cos10 · tan1: u = unit(±sin10, y, cos10). The arc
/// is symmetric about the YZ plane, so it is closest to z at x = 0: clearance atan(y / cos10)
/// = 1 deg. The azimuth goes from ε = atan2(y, sin10) to 180 − ε, so on the branch C = −azimuth,
/// C turns by −(180 − 2ε). At 1000 mm/min over 1 mm that needs (180 − 2ε) / 0.001 deg/min,
/// far above 3600: refused. Over 100 mm at 100 mm/min it needs (180 − 2ε) deg/min: it passes.
#[test]
fn a_pass_near_the_pole_is_refused_when_c_cannot_turn_fast_enough() {
    let (s10, c10) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let y = c10 * 1f64.to_radians().tan();
    let (u0, u1) = (unit([s10, y, c10]), unit([-s10, y, c10]));
    let eps = y.atan2(s10).to_degrees();
    let want_turn = -(180.0 - 2.0 * eps);

    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = start(&mut sv, u0);
    let err = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits(3600.0));
    match err {
        Err(KinematicsError::PoleRate { move_index, ref axis, clearance_deg, turn_deg, .. }) => {
            assert_eq!(move_index, 7);
            assert_eq!(axis, "C");
            assert!((clearance_deg - 1.0).abs() < 1e-9, "{clearance_deg}");
            assert!((turn_deg - want_turn).abs() < 1e-7, "{turn_deg} vs {want_turn}");
        }
        other => panic!("expected PoleRate, got {other:?}"),
    }
    let sol = sv.solve_move(&s, &mv(u0, u1, 100.0, 100.0), &limits(3600.0)).expect("slow pass");
    assert!((sol.turn_delta - want_turn).abs() < 1e-7, "{sol:?}");
    assert!((sol.end.angles[1] - (s.angles[1] + want_turn)).abs() < 1e-7, "{sol:?}");
}

/// Both ends at polar 99 (azimuth 0 and 120) are inside B travel ±105, but the arc dips below
/// them: by symmetry the farthest point from z is the midpoint, at
/// z = 2 cos99 / sqrt(2 + 2 (sin²99 cos120 + cos²99)), polar ≈ 107.6. On the branch B = −polar
/// that is B ≈ −107.6 < −105: refused inside the move. With travel ±110 the move passes.
#[test]
fn a_tilt_out_of_travel_only_inside_the_move_is_refused() {
    let (u0, u1) = (unit_from_polar(99.0, 0.0), unit_from_polar(99.0, 120.0));
    let (s99, c99) = (99f64.to_radians().sin(), 99f64.to_radians().cos());
    let dot = s99 * s99 * 120f64.to_radians().cos() + c99 * c99;
    let polar_mid = (2.0 * c99 / (2.0 + 2.0 * dot).sqrt()).acos().to_degrees();
    let mut sp = bc_table();
    sp.rotaries[0].travel = Some((-105.0, 105.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let s = start(&mut sv, u0);
    assert!(deg_close(s.angles[0], -99.0), "{s:?}");
    let err = sv.solve_move(&s, &mv(u0, u1, 50.0, 500.0), &limits(3600.0));
    match err {
        Err(KinematicsError::InteriorTravel { ref axis, needs, .. }) => {
            assert_eq!(axis, "B");
            assert!((needs + polar_mid).abs() < 1e-7, "{needs} vs -{polar_mid}");
        }
        other => panic!("expected InteriorTravel, got {other:?}"),
    }
    sp.rotaries[0].travel = Some((-110.0, 110.0));
    let mut sv = ChainSolver::new(chain(&sp));
    let s = start(&mut sv, u0);
    let sol = sv.solve_move(&s, &mv(u0, u1, 50.0, 500.0), &limits(3600.0)).expect("passes");
    assert!((sol.tilt_range.0 + polar_mid).abs() < 1e-7, "{sol:?}");
}

/// From (B −30, C 0) to polar 40 at azimuth 0 the continuous end is (B −40, C 0). A stated end
/// on the other branch (B 40, C 180) is a jump inside a cut.
#[test]
fn a_branch_jump_inside_a_cut_is_refused() {
    let mut sv = ChainSolver::new(chain(&bc_table()));
    let (u0, u1) = (unit_from_polar(30.0, 0.0), unit_from_polar(40.0, 0.0));
    let s = start(&mut sv, u0);
    let m = mv(u0, u1, 5.0, 500.0);
    let ok = sv.check_move(&s, &ChainPose { xyz: [0.0; 3], angles: [-40.0, 0.0], at_pole: false }, &m, &limits(3600.0));
    assert!(ok.is_ok(), "{ok:?}");
    let jump = ChainPose { xyz: [0.0; 3], angles: [40.0, 180.0], at_pole: false };
    let err = sv.check_move(&s, &jump, &m, &limits(3600.0));
    assert!(matches!(err, Err(KinematicsError::BranchChange { move_index: 7, ref axis, .. }) if axis == "B"), "{err:?}");
}

/// Head/table, B head with C table: from polar 10 at azimuth 0, branch (B 10, C 0), through the
/// pole to azimuth 180: the continuous end is (B −10, C 0), since (B −t, C 180 − a) at
/// a = 180 gives C 0.
#[test]
fn head_table_pass_through_the_pole() {
    let c = chain(&spec(vec![
        rot("B", Side::Head, [0.0, 1.0, 0.0], [0.0; 3], Some((-120.0, 120.0))),
        rot("C", Side::Table, [0.0, 0.0, 1.0], [0.0; 3], None),
    ]));
    let mut sv = ChainSolver::new(c);
    let (u0, u1) = (unit_from_polar(10.0, 0.0), unit_from_polar(10.0, 180.0));
    let s = start(&mut sv, u0);
    assert!(deg_close(s.angles[0], 10.0) && deg_close(s.angles[1], 0.0), "{s:?}");
    let sol = sv.solve_move(&s, &mv(u0, u1, 1.0, 1000.0), &limits(3600.0)).expect("passes");
    assert!(sol.through_pole && (sol.end.angles[0] + 10.0).abs() < 1e-7 && sol.end.angles[1].abs() < 1e-7, "{sol:?}");
}

/// A 45-degree nutating table with a limited C: the turn of C inside a move is not proven for a
/// non-orthogonal chain, so the move is refused by name.
#[test]
fn a_non_orthogonal_chain_with_a_limited_turn_axis_is_refused_in_a_move() {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let mut sp = spec(vec![
        rot("B", Side::Table, [0.0, -s, s], [0.0; 3], Some((-180.0, 180.0))),
        rot("C", Side::Table, [0.0, 0.0, 1.0], [0.0; 3], Some((-360.0, 360.0))),
    ]);
    sp.weights = [1.0, 1.0];
    let mut sv = ChainSolver::new(chain(&sp));
    let (u0, u1) = (unit_from_polar(40.0, 0.0), unit_from_polar(40.0, 30.0));
    let st = start(&mut sv, u0);
    let err = sv.solve_move(&st, &mv(u0, u1, 10.0, 500.0), &limits(3600.0));
    assert!(matches!(err, Err(KinematicsError::ChainShape { .. })), "{err:?}");
}

/// The arc of the test above (clearance 1 deg, C turns −(180 − 2ε)) as a pure reorientation (no
/// tip length) and as a rapid that also moves the tip 10 mm. Neither has a tip time (no tip length,
/// or no feed): the block time is the rotary bound alone
/// (decision record 3.10), so the post slows the block to the C ceiling and the turn is not
/// refused for rate; the move gives its turn for that bound. With no C ceiling stated, both are
/// refused, as every pass beside the pole is.
#[test]
fn a_move_with_no_tip_time_beside_the_pole_is_timed_by_the_rotary_ceiling() {
    let (s10, c10) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let y = c10 * 1f64.to_radians().tan();
    let (u0, u1) = (unit([s10, y, c10]), unit([-s10, y, c10]));
    let want_turn = -(180.0 - 2.0 * y.atan2(s10).to_degrees());
    let reorient = mv(u0, u1, 0.0, 1000.0);
    let rapid = MoveInput { feed: None, tip_length: 10.0, to_tip: [10.0, 0.0, 0.0], ..reorient };

    let mut sv = ChainSolver::new(chain(&bc_table()));
    let s = start(&mut sv, u0);
    for m in [reorient, rapid] {
        let sol = sv.solve_move(&s, &m, &limits(3600.0)).expect("timed by the C ceiling");
        assert!((sol.turn_delta - want_turn).abs() < 1e-7, "{m:?}: {sol:?}");
        let unstated = MoveLimits { rate_deg_min: [Some(3600.0), None], ..limits(3600.0) };
        let err = sv.solve_move(&s, &m, &unstated);
        assert!(matches!(err, Err(KinematicsError::PoleRate { .. })), "{m:?}: {err:?}");
    }
}
