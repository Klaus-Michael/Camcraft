//! Which stretches of a level edge a ride covered (#6594 S3a).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::*;

fn edge(curve: FlatCurve) -> LevelEdge {
    LevelEdge { curve, z: 5.0, off_level: 0.0, gap: 0.001, ends: [[0.0, 0.0]; 2] }
}

fn covered(e: LevelEdge, pieces: &[Piece]) -> bool {
    let mut c = Cover::new(1);
    for m in pieces {
        c.add(0, &e, m);
    }
    c.whole(&[e])
}

#[test]
fn a_line_is_covered_only_from_end_to_end() {
    let e = edge(FlatCurve::Line { a: [0.0, 0.0], b: [10.0, 0.0] });
    let go = |a: f64, b: f64| Piece::Line { a: [a, 0.0], b: [b, 0.0] };
    assert!(covered(e, &[go(0.0, 10.0)]));
    assert!(covered(e, &[go(10.0, 4.0), go(0.0, 4.0)]), "each way, in any order");
    assert!(covered(e, &[go(0.005, 5.0), go(5.005, 9.995)]), "a corner's share");
    assert!(!covered(e, &[]), "nothing ran here");
    assert!(!covered(e, &[go(0.0, 4.0), go(4.02, 10.0)]), "a hole");
    assert!(!covered(e, &[go(0.02, 10.0)]), "the start");
    assert!(!covered(e, &[go(0.0, 9.98)]), "the end");
    assert!(!covered(e, &[go(0.0, 5.0), go(0.0, 5.0)]), "one half two times");
    assert!(!Cover::new(0).whole(&[e]), "an edge outside the list");
}

#[test]
fn an_arc_is_covered_by_its_angles_also_across_the_cut_and_backwards() {
    let on = |t: f64| [4.0 * t.cos(), 4.0 * t.sin()];
    let turn = |t0: f64, t1: f64| Piece::arc(on(t0), on(t1), [0.0, 0.0], t1 > t0).expect("arc");
    // From 135 to 225 degrees: the angle jumps at 180.
    let e = edge(FlatCurve::Arc { c: [0.0, 0.0], r: 4.0, lo: 0.75 * PI, span: FRAC_PI_2 });
    assert!(covered(e, &[turn(0.75 * PI, 1.25 * PI)]));
    assert!(covered(e, &[turn(1.25 * PI, PI), turn(0.75 * PI, PI)]));
    assert!(covered(e, &[turn(0.749 * PI, 1.251 * PI)]), "a hair before the start");
    assert!(!covered(e, &[turn(0.75 * PI, 1.2 * PI)]));
    assert!(covered(e, &[Piece::Line { a: on(0.75 * PI), b: on(1.25 * PI) }]), "a chord covers what it spans");
    let ring = edge(FlatCurve::Arc { c: [0.0, 0.0], r: 4.0, lo: 1.0, span: TAU });
    let quarters: Vec<Piece> = (0..4).map(|i| f64::from(i) * FRAC_PI_2).map(|t| turn(t, t + FRAC_PI_2)).collect();
    assert!(covered(ring, &quarters), "a ring that starts in the middle of a move");
    assert!(!covered(ring, &quarters[..3]));
}
