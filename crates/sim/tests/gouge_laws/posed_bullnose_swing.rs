//! #8168: the posed sweep of a bull nose on a TURNING pass read a false
//! `Gouge` on the corner just above the flat. The sweep reads a cut across
//! the cutter (radially, `verify::swept`); on a sloped corner that reading
//! is the true depth over the sine of the slope, several times the depth.
//! The pose swing of an interval was taken off the allowance as a plain
//! length, so a proved pass whose pose turns read as a gouge. Now the
//! swing is weighed on the eroded cutter (the point set the true depth
//! reads), so a true depth inside the allowance reads clean, and a depth
//! past it still reads as a `Gouge`.
//!
//! Provenance: the lowest point of a torus corner (radius `cr`, ring
//! radius `flat`) whose axis leans by `t` stands `cr cos t - flat sin t -
//! cr` from the tip (elementary geometry); our own fixture, the closed box
//! of `posed_flat_gouge`.
//!
//! Gate map (#8168): covers camcraft_sim::verify (finish, posed_gouge, posed_erode).

use camcraft_sim::cl::{angles_to_axis, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, Cutter, EnvelopeUnjudgedWhy, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const HALF: f64 = 30.0;
/// The allowance of the cut (the finish tolerance).
const TOL: f64 = 0.05;
/// The A letter of the lean, degrees; B turns from `-B_TURN` to `B_TURN`.
const A_LEAN: f64 = 15.0;
const B_TURN: f64 = 1.0;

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

/// A closed box, outward wound (12 triangles).
fn solid_box(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))])
        .collect()
}

/// The tip stands at the origin; each pose in `poses` (letters, degrees)
/// is reached by a 1 micron feed, so the pose turns inside the move.
fn turning_path(poses: &[[f64; 3]]) -> Toolpath {
    let tip = Point3::new(0.0, 0.0, 0.0);
    let ax = |l: [f64; 3]| angles_to_axis(l);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 25.0), None),
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), tip, None),
        Move::new(MoveKind::Plunge, tip, tip, Some(300.0)),
    ];
    for m in &mut moves {
        m.axis = ax(poses[0]);
    }
    let mut at = tip;
    for l in &poses[1..] {
        let next = Point3::new(at.x + 0.001, 0.0, 0.0);
        let mut m = Move::new(MoveKind::Feed, at, next, Some(1200.0));
        m.axis = ax(*l);
        moves.push(m);
        at = next;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), lost: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn judge(path: &Toolpath, facets: &[Triangle], corner_r: f64) -> Vec<Warning> {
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
        finish_tol: Some(TOL),
        cutter: Some(Cutter { corner_r, ..Cutter::flat(&tool) }),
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

/// The height of the lowest point of the cutter over its tip at the
/// letters `[A, B, 0]`: a torus corner `cr` on a ring `R - cr`, or the
/// rim of a flat end (`cr` 0).
fn low_point(a: f64, b: f64, cr: f64) -> f64 {
    let t = (a.to_radians().cos() * b.to_radians().cos()).acos();
    cr * t.cos() - (R - cr) * t.sin() - cr
}

/// The turning pass: A 15, B -1 -> 0 -> +1 about the fixed tip. The lean
/// is deepest at the ends; over the plate top `depth` under the lowest
/// point there, the true depth of the whole pass is `depth`.
fn pass_over(depth: f64, cr: f64) -> Vec<Warning> {
    let top = low_point(A_LEAN, B_TURN, cr) + depth;
    let plate = solid_box([-HALF, -HALF, -10.0], [HALF, HALF, top]);
    let path = turning_path(&[[A_LEAN, -B_TURN, 0.0], [A_LEAN, 0.0, 0.0], [A_LEAN, B_TURN, 0.0]]);
    judge(&path, &plate, cr)
}

#[test]
fn a_bull_nose_corner_inside_the_allowance_on_a_turning_pass_reads_clean() {
    // True depth 0.010 mm against the allowance 0.05. The corner touches
    // the plate 0.034 mm over the flat (cr (1 - cos 15)): the cut read
    // across the cutter there is the depth / sin 15, about 0.035 at the
    // middle pose, over the 0.026 that the pose swing left of the
    // allowance. Before #8168 this read `Gouge`.
    let warns = pass_over(0.010, 1.0);
    assert!(!gouges(&warns), "a 0.010 mm bull-nose graze on a turning pass is no gouge at tol 0.05: {warns:?}");
    assert!(unjudged(&warns).is_empty(), "the pass is judged, not skipped: {warns:?}");
}

#[test]
fn a_bull_nose_corner_past_the_allowance_on_a_turning_pass_is_a_gouge() {
    // True depth 0.06 mm, past the allowance 0.05: still a gouge.
    let warns = pass_over(0.06, 1.0);
    assert!(gouges(&warns), "a 0.06 mm bull-nose cut on a turning pass is a gouge: {warns:?}");
    // Just past it, on the corner where the cut is read across the slope.
    let just = pass_over(TOL + 0.002, 1.0);
    assert!(gouges(&just), "0.052 mm past 0.05 is a gouge: {just:?}");
}

#[test]
fn a_flat_end_rim_on_a_turning_pass_reads_as_before() {
    // A square rim has no slope to weigh: a 0.010 mm graze is clean and a
    // 0.06 mm cut is a gouge, as before #8168.
    let clean = pass_over(0.010, 0.0);
    assert!(!gouges(&clean), "{clean:?}");
    assert!(unjudged(&clean).is_empty(), "{clean:?}");
    let deep = pass_over(0.06, 0.0);
    assert!(gouges(&deep), "{deep:?}");
}

/// A held lean: A 15, B 0 on every move about the fixed tip (no swing),
/// over a plate `dip` above the lowest point of the corner.
fn held_over(dip: f64, cr: f64) -> Vec<Warning> {
    let top = low_point(A_LEAN, 0.0, cr) + dip;
    let plate = solid_box([-HALF, -HALF, -10.0], [HALF, HALF, top]);
    let pose = [A_LEAN, 0.0, 0.0];
    judge(&turning_path(&[pose, pose, pose]), &plate, cr)
}

#[test]
fn a_held_leaning_bull_nose_reads_its_true_depth_against_the_allowance() {
    // #8168 changes a held lean too: its corner is read on the core at the
    // full allowance, not radially. A dip of 0.049 (inside 0.05) is clean;
    // the radial reading flagged it (about 0.049 / sin 15 across the
    // corner). A dip of 0.052, past the allowance, is still a gouge.
    let inside = held_over(0.049, 1.0);
    assert!(!gouges(&inside), "a held 0.049 mm corner dip at tol 0.05 is no gouge: {inside:?}");
    assert!(unjudged(&inside).is_empty(), "{inside:?}");
    let past = held_over(TOL + 0.002, 1.0);
    assert!(gouges(&past), "a held 0.052 mm corner dip past tol 0.05 is a gouge: {past:?}");
}

/// A held lean of A `lean` (degrees) beside a vertical wall that stands
/// `dip` inside the farthest point of a bull nose `r` / `cr` whose flute
/// `fl` may end inside its corner (#8190 review, probe B).
fn held_beside_wall(r: f64, cr: f64, fl: f64, lean: f64, dip: f64) -> Vec<Warning> {
    let t = lean.to_radians();
    let rho = |s: f64| (r - cr) + (cr * cr - (cr - s).max(0.0).powi(2)).max(0.0).sqrt();
    // Axis (0, -sin t, cos t): a point at height s, radius rho(s), stands
    // at Y = rho(s) cos t - s sin t at its farthest.
    let n = 20_000;
    let far = (0..=n).map(|i| fl * i as f64 / n as f64).map(|s| rho(s) * t.cos() - s * t.sin()).fold(f64::NEG_INFINITY, f64::max);
    let wall = solid_box([-HALF, far - dip, -10.0], [HALF, HALF, 10.0]);
    let pose = [lean, 0.0, 0.0];
    let path = turning_path(&[pose, pose, pose]);
    let region = region();
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: fl, shank_radius: 1.0, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &region,
        model: Some(&wall),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        cutter: Some(Cutter { corner_r: cr, ..Cutter::flat(&tool) }),
        ..Default::default()
    };
    verify(&path, &cx)
}

#[test]
fn a_bull_nose_whose_flute_ends_inside_its_corner_still_reads_a_rim_cut() {
    // #8190 review (probe B): a flute shorter than its corner ends on a
    // sharp rim on the slope; the true-depth core would stop short of it
    // and read these cuts clean. Such a stack keeps the radial reading,
    // which reads them as before. R 6 / corner 5 / flute 1 at 1.3 x tol,
    // and a round insert R 16 / corner 6 / flute 5 at 1.01 x tol.
    let stub = held_beside_wall(6.0, 5.0, 1.0, 3.0, 1.3 * TOL);
    assert!(gouges(&stub), "a 1.3 x tol rim cut of a 1 mm flute on a 5 mm corner is a gouge: {stub:?}");
    let insert = held_beside_wall(16.0, 6.0, 5.0, 3.0, 1.01 * TOL);
    assert!(gouges(&insert), "a 1.01 x tol rim cut of a round insert is a gouge: {insert:?}");
}
