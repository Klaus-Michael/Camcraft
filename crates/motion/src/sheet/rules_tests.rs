//! Unit tests of the path-rule geometry (#4583): arc length, the split
//! of lines and arcs at interval ends, corner finding, the seam lap and
//! the signal runs.

use super::*;
use crate::sheet::rules::{CornerRule, EndRule, LeadInRule};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A 10 mm square ridden CCW from (5, 0), with a 2 mm straight lead-in
/// from (5, -2) and no lead-out.
fn square() -> (Vec<Piece>, Vec<Point2>) {
    let pieces = vec![
        Piece::Line(p(5.0, 0.0)),
        Piece::Line(p(10.0, 0.0)),
        Piece::Line(p(10.0, 10.0)),
        Piece::Line(p(0.0, 10.0)),
        Piece::Line(p(0.0, 0.0)),
        Piece::Line(p(5.0, 0.0)),
    ];
    (pieces, vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)])
}

fn stretch<'a>(pieces: &'a [Piece], nominal: &'a [Point2]) -> Stretch<'a> {
    Stretch { start: p(5.0, -2.0), pieces, ride: (2.0, 42.0), small: false, nominal, closed: true, lap: 40.0, detours: Vec::new() }
}

#[test]
fn arc_length_and_split_of_an_arc_keep_the_circle() {
    let q = Piece::Arc { to: p(0.0, 1.0), center: p(0.0, 0.0), ccw: true };
    assert!(close(piece_len(p(1.0, 0.0), q), std::f64::consts::FRAC_PI_2));
    let half = point_at(p(1.0, 0.0), q, 0.5);
    assert!(close(half.x, half.y) && close(half.x.hypot(half.y), 1.0), "{half:?}");
    let cw = Piece::Arc { to: p(0.0, 1.0), center: p(0.0, 0.0), ccw: false };
    assert!(close(piece_len(p(1.0, 0.0), cw), 1.5 * std::f64::consts::PI));
}

#[test]
fn every_square_corner_is_slowed_once_and_the_seam_is_not_doubled() {
    let (pieces, nominal) = square();
    let st = stretch(&pieces, &nominal);
    let rules = PathRules {
        corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 1.0, after: 1.0, thc_lock: true, dwell: None }),
        ..PathRules::default()
    };
    let (ivs, hits) = rule_intervals(&rules, &st);
    assert_eq!(hits, 4);
    assert_eq!(ivs.len(), 4, "no corner sits at the seam: {ivs:?}");
    let marked = split(&st, &ivs);
    let slow: f64 = {
        let mut at = st.start;
        let mut len = 0.0;
        for m in &marked {
            if m.feed < 1.0 {
                assert!(m.thc);
                len += piece_len(at, m.piece);
            }
            at = m.piece.to();
        }
        len
    };
    assert!(close(slow, 8.0), "2 mm round each of the 4 corners, got {slow}");
}

#[test]
fn a_corner_on_the_seam_is_slowed_at_both_ends_of_the_ride() {
    // Ride the square from its corner (0, 0): the seam is the corner.
    let pieces = vec![
        Piece::Line(p(0.0, 0.0)),
        Piece::Line(p(10.0, 0.0)),
        Piece::Line(p(10.0, 10.0)),
        Piece::Line(p(0.0, 10.0)),
        Piece::Line(p(0.0, 0.0)),
    ];
    let nominal = vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
    let st = Stretch { start: p(-2.0, 0.0), pieces: &pieces, ride: (2.0, 42.0), small: false, nominal: &nominal, closed: true, lap: 40.0, detours: Vec::new() };
    let rules = PathRules {
        corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 1.0, after: 1.0, thc_lock: false, dwell: None }),
        ..PathRules::default()
    };
    let (ivs, _) = rule_intervals(&rules, &st);
    // The stretch before the seam corner is the end of the lead-in.
    assert!(ivs.iter().any(|i| close(i.from, 1.0) && close(i.to, 3.0)), "{ivs:?}");
    assert!(ivs.iter().any(|i| close(i.from, 41.0) && close(i.to, 42.0)), "{ivs:?}");
}

#[test]
fn lead_in_and_cut_end_cover_their_stretches_and_the_slowest_wins() {
    let (pieces, nominal) = square();
    let st = stretch(&pieces, &nominal);
    let rules = PathRules {
        lead_in: Some(LeadInRule { feed: 0.8, thc_lock: false }),
        cut_end: Some(EndRule { distance: 3.0, feed: 0.6, thc_lock: true }),
        corner: Some(CornerRule { angle: 100.0, feed: 0.4, before: 0.0, after: 2.0, thc_lock: false, dwell: None }),
        ..PathRules::default()
    };
    let (ivs, _) = rule_intervals(&rules, &st);
    let m = split(&st, &ivs);
    assert_eq!((m[0].feed, m[0].thc), (0.8, false), "the lead-in");
    let last = m.last().unwrap();
    assert_eq!((last.feed, last.thc), (0.6, true), "the last 3 mm");
    assert!(m.iter().any(|x| x.feed == 0.4), "a corner is slower than the plain cut");
}

#[test]
fn signal_runs_join_adjacent_pieces_and_skip_empty_ones() {
    let mk = |thc: bool, sig: &[&str]| Marked {
        piece: Piece::Line(p(0.0, 0.0)),
        feed: 1.0,
        thc,
        signals: sig.iter().map(|s| (*s).to_owned()).collect(),
        dwell: None,
    };
    let (a, b, c, d) = (mk(true, &[]), mk(true, &["MARK"]), mk(false, &["MARK"]), mk(true, &[]));
    let laid = [(3, 4, &a), (4, 6, &b), (6, 7, &c), (7, 8, &d)];
    let spans = signal_spans(&laid);
    assert_eq!(
        spans,
        vec![
            SignalSpan { first: 3, last: 5, signal: Signal::ThcLock },
            SignalSpan { first: 7, last: 7, signal: Signal::ThcLock },
            SignalSpan { first: 4, last: 6, signal: Signal::Named("MARK".into()) },
        ]
    );
}

#[test]
fn projection_reads_the_nearest_point_of_the_ride() {
    let (pieces, nominal) = square();
    let st = stretch(&pieces, &nominal);
    let (s, d) = st.project(p(10.5, 5.0), st.ride).unwrap();
    assert!(close(s, 2.0 + 5.0 + 5.0) && close(d, 0.5), "{s} {d}");
}
