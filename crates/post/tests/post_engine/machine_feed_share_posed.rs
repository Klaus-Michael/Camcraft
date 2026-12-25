//! #6981: a path with ANY leaning or C-turning move is
//! judged by the slowest-axis rule in every move. A move that ends with
//! the tool upright still turns from the pose before it (a 4th-axis turn,
//! timed by the post over the move), and a non-RTCP trunnion section runs
//! upright moves on a turned platter: their part-frame shares are not the
//! machine axes' shares.
//! Provenance: our own tests.
//! Gate map (M4.4): covers post::machine.

use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{AxisLimits, Machine, MachineCheck, SourceLocation, feed_problem_in, path_posed};

fn router(x: f64, y: f64, z: f64) -> Machine {
    let ax = |n: &str, f: f64| AxisLimits { name: n.into(), feed: Some(f), ..Default::default() };
    Machine { model: "Router".into(), axes: vec![ax("X", x), ax("Y", y), ax("Z", z)], ..Default::default() }
}

fn mv(from: [f64; 3], to: [f64; 3], feed: f64, axis: Option<[f64; 3]>) -> Move {
    let mut m = Move::new(MoveKind::Feed, Point3::new(from[0], from[1], from[2]), Point3::new(to[0], to[1], to[2]), Some(feed));
    m.axis = axis;
    m
}

fn feed_findings(m: &Machine, p: &Toolpath) -> Vec<String> {
    let mut out = MachineCheck::default();
    out.check_path(m, Some(SourceLocation::Operation("Op")), p, [0.0; 3], [false; 3], false);
    out.problems.into_iter().filter(|s| s.contains("feeds")).collect()
}

/// Move 0 tilted 20 degrees about X, move 1 turns
/// back to an exactly upright pose at F3000 on X/Y 4000, Z 1500. Its
/// part-frame shares would pass it (X binds near 4000); the base refused
/// it, and so does the check now, with the base's text.
#[test]
fn a_move_that_turns_back_upright_keeps_the_slowest_axis_rule() {
    let m = router(4000.0, 4000.0, 1500.0);
    let (s, c) = (20f64.to_radians().sin(), 20f64.to_radians().cos());
    let p = Toolpath::new(vec![
        mv([0.0, 0.0, 0.0], [5.0, 0.0, 0.0], 1000.0, Some([0.0, -s, c])),
        mv([5.0, 0.0, 0.0], [15.0, 0.0, 1.0], 3000.0, Some([0.0, 0.0, 1.0])),
    ]);
    assert!(path_posed(&p.moves));
    assert_eq!(feed_findings(&m, &p), ["Op: move 1 feeds 3000 mm/min, Z tops out at 1500"]);
    // The same upright move in a path with no lean is judged per axis.
    let upright = Toolpath::new(vec![p.moves[1]]);
    assert!(!path_posed(&upright.moves));
    assert!(feed_findings(&m, &upright).is_empty());
}

/// Trunnion style: an upright XY move on a machine whose X and Y differ
/// (3000 / 2100), in a path with a leaning move (a non-RTCP section, the
/// platter turned): held to 2100 as on the base, where alone it may feed
/// 2100 * sqrt(2).
#[test]
fn an_upright_move_in_a_leaning_path_keeps_the_slowest_axis_rule() {
    let m = router(3000.0, 2100.0, 1500.0);
    let lean = Some([0.5f64.sqrt(), 0.0, 0.5f64.sqrt()]);
    let xy = mv([0.0, 0.0, 0.0], [10.0, 10.0, 0.0], 2900.0, None);
    assert_eq!(
        feed_problem_in(&m, 4, &xy, true).as_deref(),
        Some("move 4 feeds 2900 mm/min, Y tops out at 2100")
    );
    assert_eq!(feed_problem_in(&m, 4, &xy, false), None, "alone it is per axis");
    let p = Toolpath::new(vec![mv([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 500.0, lean), xy]);
    assert_eq!(feed_findings(&m, &p), ["Op: move 1 feeds 2900 mm/min, Y tops out at 2100"]);
}

/// Indexed sides: every move upright in the setup frame, so the
/// whole path keeps the per-axis rule (a 1:10 finishing slope at 4000).
#[test]
fn an_all_upright_path_keeps_the_per_axis_rule() {
    let m = router(4000.0, 4000.0, 1500.0);
    let p = Toolpath::new(vec![
        mv([0.0, 0.0, 0.0], [10.0, 0.0, -1.0], 4000.0, None),
        mv([10.0, 0.0, -1.0], [20.0, 0.0, -2.0], 4000.0, Some([0.0, 0.0, 1.0])),
    ]);
    assert!(!path_posed(&p.moves));
    assert!(feed_findings(&m, &p).is_empty());
}
