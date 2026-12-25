//! #4885: the measure of a Face path goes red on a broken path. One good
//! zigzag of 13 rows on 80 x 50 with a flat mill of 8 mm, and one change at
//! a time: each must be seen by the measure, and the good path is clean.
//!
//! Gate map (#4885): covers the test helper `kernel_laws/face_measure`.
//! Provenance: our own tests.

use super::face_measure::{Job, Report, assembly, measure};
use camcraft_cl::cl::{Move, MoveKind};
use camcraft_cl::geometry::Point3;

const Z: f64 = -1.0;
const CLEAR: f64 = 10.0;

fn job() -> Job {
    Job {
        stock: [0.0, 0.0, 80.0, 50.0],
        top: 0.0,
        floor: Z,
        flat_r: 4.0,
        cut_r: 4.0,
        step: Some(1.0),
        stepover: Some(4.0),
        jaws: Vec::new(),
        bands: assembly(4.0, 15.0, 4.0, 40.0, 20.0, 40.0),
        bottom: Some(-1.0),
        feed: Some(1000.0),
        plunge_feed: Some(1000.0),
        clearance: Some(CLEAR),
    }
}

/// The 13 row centres of the recipe: the first row hangs over the low edge.
fn rows() -> Vec<f64> {
    let p = 50.0 / 13.0;
    (0..13).map(|i| p - 4.0 + f64::from(i) * p).collect()
}

fn mv(kind: MoveKind, a: [f64; 3], b: [f64; 3]) -> Move {
    let feed = (kind != MoveKind::Rapid).then_some(1000.0);
    Move::new(kind, Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), feed)
}

/// A zigzag over `ys` at height `z`, from x -5 to 85 and back, entered in the air beside the stock.
fn zigzag(ys: &[f64], z: f64, x_end: f64) -> Vec<Move> {
    let mut out = vec![mv(MoveKind::Rapid, [-5.0, ys[0], CLEAR], [-5.0, ys[0], CLEAR]), mv(MoveKind::Plunge, [-5.0, ys[0], CLEAR], [-5.0, ys[0], z])];
    let mut at = [-5.0, ys[0], z];
    for (i, y) in ys.iter().enumerate() {
        let to_x = if i % 2 == 0 { x_end } else { -5.0 };
        if (at[1] - y).abs() > 1e-9 {
            out.push(mv(MoveKind::Feed, at, [at[0], *y, z]));
            at[1] = *y;
        }
        out.push(mv(MoveKind::Feed, at, [to_x, *y, z]));
        at[0] = to_x;
    }
    out.push(mv(MoveKind::Rapid, at, [at[0], at[1], CLEAR]));
    out
}

fn read(moves: &[Move], j: &Job) -> Report {
    measure(moves, j)
}

#[test]
fn the_good_path_is_clean_and_the_strips_are_equal() {
    let (j, ys) = (job(), rows());
    let r = read(&zigzag(&ys, Z, 85.0), &j);
    assert!(r.ok(&j), "{}", r.line(&j));
    let (a, m, b) = r.first_mid_last();
    assert!((a - 50.0 / 13.0).abs() < 1e-6 && (m - a).abs() < 1e-6 && (b - a).abs() < 1e-6, "{a} {m} {b}");
    assert_eq!((r.retracts, r.strips.len(), r.levels.len()), (1, 13, 1));
}

#[test]
fn each_broken_path_goes_red() {
    let (j, ys) = (job(), rows());
    let red = |why: &str, moves: Vec<Move>, j: &Job| {
        let r = read(&moves, j);
        assert!(!r.ok(j), "{why} was not seen: {}", r.line(j));
        r
    };
    // The first row moved inward by R, or deleted: the edge stays swept (the second row reaches it), but the first
    // strip is 7.8 mm: the full width of the cutter, over the step of 4.
    let mut a = ys.clone();
    a[0] += 4.0;
    let r = red("first row inward by R", zigzag(&a, Z, 85.0), &j);
    assert!(r.left_at_floor() < 0.01 && r.strips[0] > 7.0, "{}", r.line(&j));
    let r = red("first row deleted", zigzag(&ys[1..], Z, 85.0), &j);
    assert!(r.left_at_floor() < 0.01 && r.strips[0] > 7.0, "{}", r.line(&j));
    // The first row moved out by D: the low edge is left uncut.
    a[0] = ys[0] + 8.0;
    a.remove(1);
    assert!(red("the low edge left", zigzag(&a, Z, 85.0), &j).left_at_floor() > 1.0);
    // The last row deleted, and a row dropped from the middle.
    assert!(red("last row deleted", zigzag(&ys[..12], Z, 85.0), &j).left_at_floor() > 1.0);
    let mut b = ys.clone();
    b.remove(6);
    let r = red("one row dropped", zigzag(&b, Z, 85.0), &j);
    assert!(r.left_at_floor() < 0.01 && r.strips.iter().any(|w| *w > 7.0), "a single row is no gap, but a strip of two pitches: {}", r.line(&j));
    b.remove(6);
    assert!(red("two rows dropped", zigzag(&b, Z, 85.0), &j).worst_gap > 0.5);
    // A row that stops short of the stock end (the odd rows start at the far end).
    assert!(red("end truncated", zigzag(&ys, Z, 70.0), &j).left_at_floor() > 1.0);
    // A cut 0.02 below the face.
    assert!(red("below the face", zigzag(&ys, Z - 0.02, 85.0), &j).min_tip < Z);
    // The floor not reached: the face is left 0.5 above it.
    red("one level short", zigzag(&ys, Z + 0.5, 85.0), &j);
    // A descent as a rapid through the stock.
    let mut c = zigzag(&ys, Z, 85.0);
    c[1] = mv(MoveKind::Rapid, [-5.0, ys[0], CLEAR], [-5.0, ys[0], Z]);
    c.insert(1, mv(MoveKind::Rapid, [-5.0, ys[0], CLEAR], [40.0, ys[0], CLEAR]));
    c.insert(2, mv(MoveKind::Rapid, [40.0, ys[0], CLEAR], [40.0, ys[0], Z]));
    assert!(red("rapid through stock", c, &j).rapid_in_stock > 0);
}

#[test]
fn a_jaw_that_clears_the_tip_but_not_the_holder_is_seen() {
    let ys = rows();
    // The jaw stands at X 95 to 105, 60 to 80 mm: the cutter (R 4, flute 15) and the shank (to 55) never reach it, the holder (R 20, from 55) does.
    let holder_only = Job { jaws: vec![[95.0, -10.0, 60.0, 105.0, 60.0, 80.0]], ..job() };
    let r = read(&zigzag(&ys, Z, 85.0), &holder_only);
    assert!(!r.ok(&holder_only) && r.jaw_cutter == 0 && r.jaw_holder > 0, "{}", r.line(&holder_only));
    // A jaw beside the cutter at the tip height: the cutter strikes it.
    let low = Job { jaws: vec![[82.0, -10.0, -5.0, 90.0, 60.0, 5.0]], ..job() };
    assert!(read(&zigzag(&ys, Z, 85.0), &low).jaw_cutter > 0);
    // A jaw out of reach: clean.
    let far = Job { jaws: vec![[130.0, -10.0, -5.0, 140.0, 60.0, 30.0]], ..job() };
    assert!(read(&zigzag(&ys, Z, 85.0), &far).ok(&far));
}

#[test]
fn a_bite_over_the_step_is_seen() {
    let (j, ys) = (Job { floor: -2.0, ..job() }, rows());
    // One level 2 mm under the top: the bite of 2 is over the step of 1.
    let r = read(&zigzag(&ys, -2.0, 85.0), &j);
    assert!(!r.ok(&j) && (r.max_bite - 2.0).abs() < 1e-9, "{}", r.line(&j));
}
