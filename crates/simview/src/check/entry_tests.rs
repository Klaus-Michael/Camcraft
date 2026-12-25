//! Unit tests of the entry check state (#7967): the position-gap close of
//! `Entry::step`, which no program reaches through the stock check (a skipped,
//! blind or posed move already ends the hole) and which stays as a defence.
//! Provenance: our own moves; the review of PR #7977 named the gap.

use super::*;

fn down(x: f64, z0: f64, z1: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(x, 0.0, z0), Point3::new(x, 0.0, z1), Some(300.0))
}

fn open_hole(e: &mut Entry) {
    let stock = Standing { surface: Some(20.0), clear_from: 20.0 };
    e.hole = Some(Hole { stock, from: 20.0, min_z: 10.0, resolved: false, under_res: None, open: None, harmless: false });
}

#[test]
fn a_feed_that_does_not_start_where_the_last_move_ended_starts_a_new_hole() {
    let mut e = Entry::default();
    assert!(e.step(&down(0.0, 20.0, 10.0)));
    open_hole(&mut e);
    // The next feed starts where the last one ended: the same hole.
    assert!(e.step(&down(0.0, 10.0, 8.0)));
    assert!(!e.needs_surface(), "a continuous feed keeps the hole");
    // A gap along Z at the same XY: the stock between is not known, so the hole ends.
    assert!(e.step(&down(0.0, 5.0, 2.0)));
    assert!(e.needs_surface(), "a gap in Z ends the hole");
    // A gap in XY ends it also.
    open_hole(&mut e);
    assert!(e.step(&down(3.0, 2.0, 1.0)));
    assert!(e.needs_surface(), "a gap in XY ends the hole");
}
