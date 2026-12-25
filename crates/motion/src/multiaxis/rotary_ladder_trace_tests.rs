//! Pins of the level-above match under a lead or a lag (#7574): a chord
//! is skipped only when every occurrence of its window wrote a move the
//! levels above emitted bit for bit, and a span not written one move a
//! window matches nothing.

use super::*;
use crate::cl::Move;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn mv(kind: MoveKind, from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move::new(kind, from, to, Some(100.0)).attach_axis(axis)
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const TILT: [f64; 3] = [0.6, 0.0, 0.8];

/// A plunge, then two chords: 0 -> 1 -> 2 along X.
fn path(second_pose: [f64; 3]) -> Toolpath {
    let (a, b, c) = (p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(2.0, 0.0, 0.0));
    Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, p(0.0, 0.0, 9.0), p(0.0, 0.0, 5.0), Some(UP)),
            mv(MoveKind::Plunge, p(0.0, 0.0, 5.0), a, Some(UP)),
            mv(MoveKind::Feed, a, b, Some(UP)),
            mv(MoveKind::Feed, b, c, Some(second_pose)),
        ],
        ..Toolpath::default()
    }
}

#[test]
fn a_motion_reads_the_pose_the_move_before_left() {
    let m = motions(&path(TILT));
    assert_eq!(m.len(), 4);
    assert!(m[0].is_none(), "a rapid, and no pose held before it");
    let feed = m[3].expect("a chord");
    // Its start pose is the one move 2 stated, its end pose its own.
    assert_eq!(&feed[3..6], &UP.map(f64::to_bits));
    assert_eq!(&feed[9..12], &TILT.map(f64::to_bits));
    // The same two tips under another end pose are another motion.
    assert_ne!(motions(&path(UP))[3], m[3]);
}

#[test]
fn a_chord_is_skipped_only_when_every_occurrence_matched() {
    let centres = [p(0.0, 0.0, 2.0), p(1.0, 0.0, 2.0), p(2.0, 0.0, 2.0)];
    let level = path(TILT);
    let above: HashSet<Motion> = motions(&level).into_iter().flatten().collect();
    // Moves 2 and 3 are the span's chords, one a window.
    let t = Trace::default();
    record(&t, &centres, 2, 4);
    let m = matched(&t, &level, &above);
    assert!(retraced(&m, centres[0], centres[1]) && retraced(&m, centres[1], centres[2]));
    // A level whose second chord leaves under another pose: that chord
    // was never swept above, the first one was.
    let other = path(UP);
    let t = Trace::default();
    record(&t, &centres, 2, 4);
    let m = matched(&t, &other, &above);
    assert!(retraced(&m, centres[0], centres[1]) && !retraced(&m, centres[1], centres[2]));
    // The same window again, written by an unmatched move: not skipped.
    let t = Trace::default();
    record(&t, &centres, 2, 4);
    record(&t, &centres[..2], 3, 4); // window 0 -> 1, now on move 3
    let m = matched(&t, &other, &above);
    assert!(!retraced(&m, centres[0], centres[1]), "one occurrence matched, the other not");
}

#[test]
fn a_span_not_written_one_move_a_window_matches_nothing() {
    let centres = [p(0.0, 0.0, 2.0), p(1.0, 0.0, 2.0), p(2.0, 0.0, 2.0)];
    let level = path(TILT);
    let above: HashSet<Motion> = motions(&level).into_iter().flatten().collect();
    let t = Trace::default();
    record(&t, &centres, 2, 3); // the builder dropped a move
    assert!(t.borrow().iter().all(|(_, at)| at.is_none()));
    assert!(matched(&t, &level, &above).is_empty());
    // Nothing above: nothing matched.
    let t = Trace::default();
    record(&t, &centres, 2, 4);
    assert!(matched(&t, &level, &HashSet::new()).is_empty());
}
