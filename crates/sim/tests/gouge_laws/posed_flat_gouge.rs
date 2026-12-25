//! #7520: a flat end mill on a LEANING pose is judged on its real shape.
//! Before the fix a leaning move of a flat or bull-nose cutter read "not
//! judged" (the post stayed held, nothing was measured); a ball-only reading
//! could not see the rim of a tilted flat tool at all. Now the rim and the
//! corner are swept against the part, on the rotary kinds too (#7523); a pose
//! the law cannot judge (an arc) still says so by name and holds the post.
//!
//! Provenance: a flat disc of radius R whose axis leans by `t` from the
//! vertical dips R*sin(t) below its centre (elementary geometry); our own
//! fixtures (the plate of `envelope_unjudged`).
//!
//! Gate map (#7520): covers camcraft_sim::verify (finish, posed_gouge).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, Cutter, EnvelopeUnjudgedWhy, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const HALF: f64 = 15.0;
const TILT_DEG: f64 = 30.0;

/// A flat plate, top at Z 0.
fn plate() -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    vec![
        Triangle::new(p(-HALF, -HALF), p(HALF, -HALF), p(HALF, HALF)),
        Triangle::new(p(-HALF, -HALF), p(HALF, HALF), p(-HALF, HALF)),
    ]
}

fn region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-HALF, -HALF),
        Point2::new(HALF, -HALF),
        Point2::new(HALF, HALF),
        Point2::new(-HALF, HALF),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// A rapid in, a plunge to the face (move 2, the first cut) and two feeds
/// along X, every move holding the axis leaned `TILT_DEG` about X, the tip
/// at height `z`.
fn leaning_path(z: f64) -> Toolpath {
    let t = TILT_DEG.to_radians();
    let a = Some([0.0, t.sin(), t.cos()]);
    let (x0, y) = (-10.0, -5.0);
    let at = |x: f64, z: f64| Point3::new(x, y, z);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, at(x0, 25.0), at(x0, 25.0), None),
        Move::new(MoveKind::Rapid, at(x0, 25.0), at(x0, 2.0), None),
        Move::new(MoveKind::Plunge, at(x0, 2.0), at(x0, z), Some(300.0)),
        Move::new(MoveKind::Feed, at(x0, z), at(x0 + 4.0, z), Some(1200.0)),
        Move::new(MoveKind::Feed, at(x0 + 4.0, z), at(x0 + 8.0, z), Some(1200.0)),
    ];
    for m in &mut moves {
        m.axis = a;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), lost: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn judge(path: &Toolpath, mode: Mode, corner_r: f64) -> Vec<Warning> {
    judge_cutter(path, mode, |c| Cutter { corner_r, ..c })
}

fn judge_cutter(path: &Toolpath, mode: Mode, shape: impl Fn(Cutter) -> Cutter) -> Vec<Warning> {
    let wall = region();
    let facets = plate();
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(&facets),
        tool: &tool,
        mode,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(0.05),
        cutter: Some(shape(Cutter::flat(&tool))),
        ..Default::default()
    };
    verify(path, &cx)
}

fn gouges(w: &[Warning]) -> bool {
    w.iter().any(|w| matches!(w, Warning::Gouge { .. }))
}

fn unjudged(w: &[Warning]) -> Vec<EnvelopeUnjudgedWhy> {
    w.iter()
        .filter_map(|w| match w {
            Warning::EnvelopeUnjudged { why, .. } => Some(*why),
            _ => None,
        })
        .collect()
}

/// The rim of the tilted disc stands `R sin(30 deg)` = 1.5 mm under the tip.
const RIM_DIP: f64 = R * 0.5;

#[test]
fn the_rim_of_a_tilted_flat_tool_under_the_face_reads_as_a_gouge() {
    // Tip 0.5 mm over the plate: the rim dips 1.0 mm into it. A ball of the
    // same radius centred R along the axis would stand clear of the plate.
    let warns = judge(&leaning_path(RIM_DIP - 1.0), Mode::Envelope, 0.0);
    assert!(gouges(&warns), "the tilted flat rim cuts the plate: {warns:?}");
    assert!(unjudged(&warns).is_empty(), "the pose is judged now, not skipped: {warns:?}");
}

#[test]
fn the_same_tilted_flat_tool_with_its_rim_on_the_face_is_clean() {
    // Tip R sin(t) over the plate: the rim touches it, no more.
    let warns = judge(&leaning_path(RIM_DIP), Mode::Envelope, 0.0);
    assert!(!gouges(&warns), "a rim on the face is no gouge: {warns:?}");
    assert!(unjudged(&warns).is_empty(), "{warns:?}");
}

#[test]
fn a_bull_nose_rim_is_read_on_its_corner_radius() {
    // The corner radius rounds the rim: with corner 1.0 the lowest point of
    // the tilted nose stands less than 1.5 under the tip, so the tip that
    // gouges a square end clears a rounded one, and 1.0 mm under still cuts.
    let rounded = judge(&leaning_path(RIM_DIP - 0.2), Mode::Envelope, 1.0);
    assert!(!gouges(&rounded), "a rounded corner stands higher than the square rim: {rounded:?}");
    let deep = judge(&leaning_path(RIM_DIP - 1.5), Mode::Envelope, 1.0);
    assert!(gouges(&deep), "{deep:?}");
}

#[test]
fn a_leaning_arc_reads_not_judged_and_holds_the_post() {
    let mut path = leaning_path(RIM_DIP);
    path.moves[3].arc = Some(camcraft_sim::cl::ArcMove::xy(Point2::new(-8.0, -5.0), true));
    let warns = judge(&path, Mode::Envelope, 0.0);
    assert_eq!(unjudged(&warns), [EnvelopeUnjudgedWhy::Unjudgeable], "{warns:?}");
    assert!(warns.iter().any(|w| w.blocks_post()), "{warns:?}");
}

#[test]
fn a_flat_tool_under_the_rotary_radial_law_is_swept_on_its_real_shape() {
    // #7523 (was "reads not judged", #7520): the rotary kinds' radial law
    // measures a ball; a flat or bull-nose cutter there is swept on its real
    // shape - the rim that dips under the face is a gouge, the rim on the
    // face is clean - and its rest is not measured: the post stays held.
    let warns = judge(&leaning_path(RIM_DIP - 1.0), Mode::Rotary, 0.0);
    assert!(gouges(&warns) && unjudged(&warns).is_empty(), "{warns:?}");
    let clean = judge(&leaning_path(RIM_DIP), Mode::Rotary, 0.0);
    assert!(!gouges(&clean) && unjudged(&clean).is_empty(), "{clean:?}");
    let rest_held = |w: &[Warning]| w.iter().any(|w| matches!(w, Warning::RestUnjudged { .. }) && w.blocks_post());
    assert!(rest_held(&clean), "{clean:?}");
    // #7531 review (mutation Me): a bull nose (corner 0.5 of the radius 3) is
    // read on its corner too, never as a ball.
    let rounded = judge(&leaning_path(RIM_DIP - 1.5), Mode::Rotary, 0.5);
    assert!(gouges(&rounded) && rest_held(&rounded), "{rounded:?}");
    // Any other non-ball cutter (here a point cone) is still not judged by
    // the radial law: said by name, post held.
    let cone = judge_cutter(&leaning_path(RIM_DIP), Mode::Rotary, |c| Cutter { tip_angle: 90.0, ..c });
    assert_eq!(unjudged(&cone), [EnvelopeUnjudgedWhy::Unjudgeable], "{cone:?}");
}

// ---------------------------------------------------------------------
// The review of #7531 (two probes): a move that TURNS its pose inside the
// move. The first pins hold one constant pose, so neither case was read.
// ---------------------------------------------------------------------

use camcraft_sim::cl::angles_to_axis;

/// A closed box, outward wound (12 triangles).
fn solid_box(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    // Each face as two triangles, counter-clockwise seen from outside.
    let quads = [
        [0, 4, 6, 2], // -x
        [1, 3, 7, 5], // +x
        [0, 1, 5, 4], // -y
        [2, 6, 7, 3], // +y
        [0, 2, 3, 1], // -z
        [4, 5, 7, 6], // +z
    ];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))])
        .collect()
}

/// The tip stands at the origin the whole time; each pose in `poses` is
/// reached by a 1 micron feed (the tip is fixed, the pose turns inside the
/// move). The first pose is held by the plunge to the face.
fn turning_path(poses: &[[f64; 3]]) -> Toolpath {
    let tip = Point3::new(0.0, 0.0, 0.0);
    let ax = |l: [f64; 3]| angles_to_axis(l);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 25.0), None),
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), tip, None),
        Move::new(MoveKind::Plunge, tip, tip, Some(300.0)),
    ];
    moves[0].axis = ax(poses[0]);
    moves[1].axis = ax(poses[0]);
    moves[2].axis = ax(poses[0]);
    for l in &poses[1..] {
        let mut m = Move::new(MoveKind::Feed, tip, Point3::new(0.001, 0.0, 0.0), Some(1200.0));
        m.axis = ax(*l);
        moves.push(m);
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), lost: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn judge_solid(path: &Toolpath, facets: &[Triangle]) -> Vec<Warning> {
    let wall = region();
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(facets),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(0.05),
        cutter: Some(Cutter::flat(&tool)),
        ..Default::default()
    };
    verify(path, &cx)
}

#[test]
fn a_move_that_turns_a_and_b_together_is_swept_on_the_controllers_letters() {
    // One feed turns A 40 B -60 to A 40 B +60. The letters keep A 40, so
    // the flute top stands at Z 13.42 when B passes 0: 1.4 mm into the
    // ceiling at Z 12. A lerp of the axis VECTOR leans the tool to 59 deg
    // and its top never rises past Z 10.3: the old code read no gouge.
    let ceiling = solid_box([-30.0, -30.0, 12.0], [30.0, 30.0, 20.0]);
    let turning = judge_solid(&turning_path(&[[40.0, -60.0, 0.0], [40.0, 60.0, 0.0]]), &ceiling);
    assert!(gouges(&turning), "the letters' path holds A 40 through B 0 and cuts the ceiling: {turning:?}");
    assert!(unjudged(&turning).is_empty(), "{turning:?}");
    // The same motion cut in two at B 0 reads a gouge, as it must.
    let split = judge_solid(&turning_path(&[[40.0, -60.0, 0.0], [40.0, 0.0, 0.0], [40.0, 60.0, 0.0]]), &ceiling);
    assert!(gouges(&split), "{split:?}");
}

#[test]
fn a_gouge_just_past_the_allowance_on_a_turning_move_is_not_lost_to_the_pose_swing() {
    // A turns 0 -> 10 -> 0 about the fixed tip. A wall face stands 0.06 mm
    // (the tolerance is 0.05) inside the deepest flute side at A 10: the
    // farthest point of the flute top, 15 sin 10 + 3 cos 10 = 5.559 mm to
    // -Y. An interval's pose stands a little off the pose it stands for;
    // that error is taken off the allowance now, so the 0.06 reads.
    let wall = solid_box([-30.0, -30.0, -5.0], [30.0, -5.499, 20.0]);
    let turning = judge_solid(&turning_path(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 0.0]]), &wall);
    assert!(gouges(&turning), "a 0.06 mm gouge at A 10 is read on a turning move: {turning:?}");
    // The same wall 0.04 mm clear of the flute (a hair outside the
    // tolerance band, 0.05) is no gouge: the pad does not over-convict.
    let clear = solid_box([-30.0, -30.0, -5.0], [30.0, -5.60, 20.0]);
    let ok = judge_solid(&turning_path(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 0.0]]), &clear);
    assert!(!gouges(&ok), "{ok:?}");
}

/// As `judge`, with a stated level stepdown: the upright level rest law
/// then reads the rest of a gouge-free Waterline cut (finish.rs, #7520).
fn judge_stepdown(path: &Toolpath, corner_r: f64) -> Vec<Warning> {
    let wall = region();
    let facets = plate();
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(&facets),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(0.05),
        level_stepdown: Some(0.2),
        cutter: Some(Cutter { corner_r, ..Cutter::flat(&tool) }),
        ..Default::default()
    };
    verify(path, &cx)
}

#[test]
fn the_rest_of_a_leaning_path_stays_unjudged_and_holds_the_post() {
    // #7531 review (mutation Md): the upright level rest law measures an
    // UPRIGHT Waterline cut only. A leaning path with a stated stepdown
    // and no gouge keeps its rest unjudged and the post held; without the
    // upright guard in finish.rs the upright law would read this rest.
    // No Swarf path reaches the arm today (level_stepdown is set only for
    // Finish3D): the guard protects a later caller.
    let warns = judge_stepdown(&leaning_path(RIM_DIP), 0.0);
    assert!(
        warns.iter().any(|w| matches!(w, Warning::RestUnjudged { cells: 0, claims: 0, .. })),
        "the leaning rest stays unjudged: {warns:?}"
    );
    assert!(warns.iter().any(|w| w.blocks_post()), "the post is held: {warns:?}");
    assert!(!gouges(&warns), "the rim stands on the face, it does not cut: {warns:?}");
}
