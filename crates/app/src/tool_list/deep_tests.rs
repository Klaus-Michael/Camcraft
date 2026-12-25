//! #4095: the time estimate of a deep cycle that states the pecking group. Its chain feeds
//! the advance stop and each chip-break hop, so none of it is the rapid re-approach of a G83.
//!
//! Provenance: our own test of `tool_list::tally`; G83 is the RS-274 deep-hole peck cycle.

use super::tally;
use crate::cl::{Cycle, CycleKind, DeepPeck, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn at(z: f64) -> Point3 {
    Point3::new(0.0, 0.0, z)
}

fn mv(kind: MoveKind, from: f64, to: f64, feed: Option<f64>) -> Move {
    Move::new(kind, at(from), at(to), feed)
}

fn group() -> DeepPeck {
    DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 1.0,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

fn cycle(deep: Option<DeepPeck>) -> Cycle {
    Cycle { kind: CycleKind::Deep, xy: Point2::new(0.0, 0.0), r_z: 0.0, bottom_z: -10.0, entry_z: 0.0, peck: 5.0, dwell: 0.0, first_move: 0, deep }
}

#[test]
fn the_feed_travel_of_a_chain_with_the_group_is_counted_whole() {
    // Plunge 0 to -5 (5 mm), out to R, rapid down to the advance stop -4, feed -4 to -10 (6 mm).
    let moves = [
        mv(MoveKind::Plunge, 0.0, -5.0, Some(100.0)),
        mv(MoveKind::Rapid, -5.0, 0.0, None),
        mv(MoveKind::Rapid, 0.0, -4.0, None),
        mv(MoveKind::Plunge, -4.0, -10.0, Some(100.0)),
    ];
    let (cut, rapid, secs, _) = tally(&moves, &[cycle(Some(group()))]);
    assert!((cut - 11.0).abs() < 1e-9, "the fed advance stop is feed: {cut}");
    assert!((rapid - 9.0).abs() < 1e-9, "{rapid}");
    assert!((secs - 6.6).abs() < 1e-9, "11 mm at 100 mm/min: {secs}");
}

#[test]
fn a_plain_g83_keeps_its_rapid_re_approach() {
    // The chain of the plain Deep cycle feeds every peck from R; the control re-approaches at rapid.
    let moves = [
        mv(MoveKind::Plunge, 0.0, -5.0, Some(100.0)),
        mv(MoveKind::Rapid, -5.0, 0.0, None),
        mv(MoveKind::Plunge, 0.0, -10.0, Some(100.0)),
    ];
    let (cut, _, _, _) = tally(&moves, &[cycle(None)]);
    assert!((cut - 10.0).abs() < 1e-9, "{cut}");
}
