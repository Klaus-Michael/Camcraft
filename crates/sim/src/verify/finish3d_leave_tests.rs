//! #8072: law (f) on a ball 3D Finish that leaves stock judges the part
//! grown by the allowance, on flat ground and on a wall, and still reads
//! the bare part everywhere else. Provenance: our own fixture.

use super::finish::finish_envelope;
use super::probe::Cutter;
use super::types::{Mode, VerifyContext, Warning};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::tools::ToolGeom;

const BALL: ToolGeom = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 0.0, holder_radius: 15.0, holder_len: 30.0 };

fn quad(a: Point3, b: Point3, c: Point3, d: Point3) -> [Triangle; 2] {
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// A floor at z 0 for x < 0 and a wall at x 0 from z 0 to 20, with a top.
fn step() -> Vec<Triangle> {
    let p = Point3::new;
    let mut t = Vec::new();
    t.extend(quad(p(-20.0, -20.0, 0.0), p(0.0, -20.0, 0.0), p(0.0, 20.0, 0.0), p(-20.0, 20.0, 0.0)));
    t.extend(quad(p(0.0, 20.0, 0.0), p(0.0, -20.0, 0.0), p(0.0, -20.0, 20.0), p(0.0, 20.0, 20.0)));
    t.extend(quad(p(0.0, -20.0, 20.0), p(20.0, -20.0, 20.0), p(20.0, 20.0, 20.0), p(0.0, 20.0, 20.0)));
    t
}

/// The gouge law (f) reads for one pass along Y with its tip at (x, z).
fn gouge(x: f64, z: f64, leave: f64) -> f64 {
    let part = step();
    let path = Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(x, -10.0, z), Point3::new(x, 10.0, z), Some(500.0))]);
    let cx = VerifyContext { model: Some(&part), tool: &BALL, mode: Mode::Envelope, finish_tol: Some(0.05), gouge_tol: 0.01, z_tol: 1e-6, ball_leave: leave, ..Default::default() };
    let mut w = Vec::new();
    finish_envelope(&path, &cx, 0.01, &mut w);
    for x in &w {
        if let Warning::Envelope { gouge_mm, .. } = x {
            assert!(x.blocks_post(), "a cut into the allowance holds the post");
            return *gouge_mm;
        }
    }
    0.0
}

#[test]
fn a_cut_into_the_allowance_is_held_on_the_floor_and_on_the_wall() {
    // Floor: the tip 0.2 up, 0.5 to leave: 0.3 into the allowance.
    assert!((gouge(-10.0, 0.2, 0.5) - 0.3).abs() < 1e-6, "{}", gouge(-10.0, 0.2, 0.5));
    // Wall: the ball 0.2 off it, its tip far over the floor. A lift in Z
    // alone never opens this gap.
    assert!((gouge(-3.2, 6.0, 0.5) - 0.3).abs() < 1e-6, "{}", gouge(-3.2, 6.0, 0.5));
}

#[test]
fn a_ball_on_the_offset_surface_is_clean_and_no_allowance_reads_the_bare_part() {
    assert_eq!(gouge(-10.0, 0.5, 0.5), 0.0);
    assert_eq!(gouge(-3.5, 6.0, 0.5), 0.0);
    assert_eq!(gouge(-10.0, 0.2, 0.0), 0.0);
    assert_eq!(gouge(-3.2, 6.0, 0.0), 0.0);
    assert!((gouge(-10.0, -0.3, 0.0) - 0.3).abs() < 1e-6, "the bare part is still guarded");
}

#[test]
fn only_a_ball_finish_with_an_allowance_reads_the_grown_part() {
    let part = step();
    let nose = ToolGeom { nose_radius: 0.4, ..BALL };
    let cx = |mode, ball_leave, model: bool, finish_tol| VerifyContext { model: model.then_some(&part[..]), tool: &BALL, mode, finish_tol, ball_leave, ..Default::default() };
    let tol = Some(0.05);
    assert_eq!(super::finish_ball_leave(&cx(Mode::Envelope, 0.5, true, tol)), Some(0.5));
    assert_eq!(super::finish_ball_leave(&cx(Mode::Envelope, 0.0, true, tol)), None);
    assert_eq!(super::finish_ball_leave(&cx(Mode::Rotary, 0.5, true, tol)), None, "the rotary law has its own reader");
    assert_eq!(super::finish_ball_leave(&cx(Mode::Envelope, 0.5, false, tol)), None);
    assert_eq!(super::finish_ball_leave(&cx(Mode::Envelope, 0.5, true, None)), None);
    let turned = VerifyContext { tool: &nose, ..cx(Mode::Envelope, 0.5, true, tol) };
    assert_eq!(super::finish_ball_leave(&turned), None, "a turning nose keeps its own scan");
}

/// The allowance keeps the finish's own scope: a strip under a high
/// shelf, that two passes 6.5 mm apart leave standing, is this pass's
/// rest inside the scope and another operation's outside it.
#[test]
fn the_rest_beyond_the_allowance_is_read_inside_the_scope_only() {
    use crate::geo2d::{Loop, Point2, Region};
    let p = Point3::new;
    let mut part = crate::geometry::cube(p(-10.0, -40.0, -1.0), p(10.0, 0.0, 0.0)).facets.to_vec();
    part.extend(crate::geometry::cube(p(-10.0, -23.25, 20.0), p(10.0, -16.75, 21.0)).facets.iter().copied());
    let pass = |y: f64| Move::new(MoveKind::Feed, p(-10.0, y, 3.0), p(10.0, y, 3.0), Some(500.0));
    let path = Toolpath::new(vec![pass(-23.25), pass(-16.75)]);
    let area = |y0: f64, y1: f64| Region::new(vec![Loop::new(vec![Point2::new(-10.0, y0), Point2::new(10.0, y0), Point2::new(10.0, y1), Point2::new(-10.0, y1)]).expect("loop")]).expect("region");
    let rest = |scope: &Region| {
        let cx = VerifyContext { model: Some(&part), tool: &BALL, mode: Mode::Envelope, finish_tol: Some(1.1), gouge_tol: 0.01, z_tol: 1e-6, ball_leave: 3.0, finish_scope: Some(scope), ..Default::default() };
        let mut w = Vec::new();
        finish_envelope(&path, &cx, 0.01, &mut w);
        w.iter().any(|x| matches!(x, Warning::Envelope { rest_mm, .. } if *rest_mm > 1.1))
    };
    assert!(rest(&area(-24.0, -16.0)), "the strip in the scope is this pass's rest");
    assert!(!rest(&area(-6.0, -1.0)), "a strip outside it is not");
}

/// #7589's reach holds with an allowance: what hides under the part's own
/// roof, where the REAL ball's body would cut the roof first, is named and
/// not held. A body that ends lower keeps it as rest, as at 0.
#[test]
fn a_strip_beyond_the_real_balls_reach_is_named_and_a_reachable_one_is_held() {
    assert_eq!(under_roof(30.0, 0.0), (false, true), "beyond the real ball's reach: named, not held");
    assert_eq!(under_roof(24.0, 0.0), (true, false), "the body fits under the roof: held as rest");
}

/// The reach is an upright ball's: a pass that leans by one degree reads
/// none, so the same strip under the same long body stays held as rest.
#[test]
fn a_leaning_pass_with_an_allowance_reads_no_upright_reach() {
    assert_eq!(under_roof(30.0, 1.0), (true, false), "a leaning pass is not judged by the upright reach");
}

/// Whether the two passes under the roof (20 over the strip) hold the post,
/// and whether the strip reads beyond reach, for a body of length `body`
/// with the tool axis leaning `lean` degrees towards +Y. The real ball
/// (radius 3) reads the strip beyond a body longer than 26; the ball grown
/// to 6 only past 32.
fn under_roof(body: f64, lean: f64) -> (bool, bool) {
    let p = Point3::new;
    let mut part = crate::geometry::cube(p(-10.0, -40.0, -1.0), p(10.0, 0.0, 0.0)).facets.to_vec();
    part.extend(crate::geometry::cube(p(-10.0, -23.25, 20.0), p(10.0, -16.75, 21.0)).facets.iter().copied());
    let (s, c) = lean.to_radians().sin_cos();
    let pass = |y: f64| {
        let m = Move::new(MoveKind::Feed, p(-10.0, y, 3.0), p(10.0, y, 3.0), Some(500.0));
        if lean == 0.0 { m } else { m.with_axis([0.0, s, c]) }
    };
    let path = Toolpath::new(vec![pass(-23.25), pass(-16.75)]);
    let tool = ToolGeom { flute_len: 10.0, shank_len: body - 10.0, holder_radius: 1.0, ..BALL };
    let ball = Cutter { corner_r: 3.0, ..Cutter::flat(&tool) };
    let cx = VerifyContext { model: Some(&part), tool: &tool, cutter: Some(ball), mode: Mode::Envelope, finish_tol: Some(1.1), gouge_tol: 0.01, z_tol: 1e-6, ball_leave: 3.0, ..Default::default() };
    let mut w = Vec::new();
    finish_envelope(&path, &cx, 0.01, &mut w);
    (w.iter().any(Warning::blocks_post), w.iter().any(|x| matches!(x, Warning::BeyondReach { mm, .. } if *mm > 1.1)))
}

/// The rotary law beside this one is untouched by the upright reach: the
/// same strip stays rest for a rotary ball, and a cone (which the real-shape
/// sweep does not take) is said by name to be unjudged, never read as a ball.
#[test]
fn a_rotary_program_reads_no_upright_reach_and_its_cone_is_unjudged_by_name() {
    use super::warning::EnvelopeUnjudgedWhy;
    let p = Point3::new;
    let mut part = crate::geometry::cube(p(-10.0, -40.0, -1.0), p(10.0, 0.0, 0.0)).facets.to_vec();
    part.extend(crate::geometry::cube(p(-10.0, -23.25, 20.0), p(10.0, -16.75, 21.0)).facets.iter().copied());
    let pass = |y: f64| Move::new(MoveKind::Feed, p(-10.0, y, 3.0), p(10.0, y, 3.0), Some(500.0));
    let path = Toolpath::new(vec![pass(-23.25), pass(-16.75)]);
    let tool = ToolGeom { flute_len: 10.0, shank_len: 20.0, holder_radius: 1.0, ..BALL };
    let read = |cutter: Cutter, ball_leave: f64| {
        let cx = VerifyContext { model: Some(&part), tool: &tool, cutter: Some(cutter), mode: Mode::Rotary, finish_tol: Some(1.1), gouge_tol: 0.01, z_tol: 1e-6, ball_leave, ..Default::default() };
        let mut w = Vec::new();
        finish_envelope(&path, &cx, 0.01, &mut w);
        w
    };
    let ball = Cutter { corner_r: 3.0, ..Cutter::flat(&tool) };
    let cone = Cutter { tip_angle: 90.0, ..Cutter::flat(&tool) };
    for leave in [0.0, 3.0] {
        let w = read(ball, leave);
        assert!(!w.iter().any(|x| matches!(x, Warning::BeyondReach { .. })), "leave {leave}: {w:?}");
        let w = read(cone, leave);
        assert!(matches!(w[..], [Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }]) && w[0].blocks_post(), "leave {leave}: {w:?}");
    }
    assert!(read(ball, 3.0).iter().any(Warning::blocks_post), "the strip is held as rest");
}
