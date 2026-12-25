//! The completeness guard and the judgement of the zigzag rows (#4895 step
//! c2): an area that nothing covers is an incomplete verdict with its gap;
//! a piece is judged by its least and largest reading.

use super::*;
use crate::Loop;

fn square(s: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(-s, -s), p(s, -s), p(s, s), p(-s, s)]).unwrap()]).unwrap()
}

fn rows(opening: Opening, rows: Vec<Row>) -> LimitedRows {
    LimitedRows { opening, rows, spacing: 0.0, worst: 0.0, resolution: 0.0 }
}

#[test]
fn an_area_that_nothing_covers_is_an_incomplete_verdict_with_its_gap() {
    let o = Opening::new(Point2::new(0.0, 0.0), 0.0).unwrap();
    let v = guard(&square(10.0), rows(o, vec![]), vec![], 4.0, 0.01).unwrap();
    let Verdict::Incomplete { gaps, .. } = v else { panic!("incomplete: {v:?}") };
    let area: f64 = gaps.list().iter().map(|g| g.area_mm2()).sum();
    assert!((area - (400.0 - std::f64::consts::PI * 16.0)).abs() < 1.0, "gap area {area}");
}

#[test]
fn rows_that_cover_the_area_are_a_done_verdict() {
    // Two rows of the square of half side 7, 4 apart: the discs of radius 4 cover it.
    let o = Opening::new(Point2::new(0.0, 0.0), 0.0).unwrap();
    let row = |index, y: f64| Row { index, from: Point2::new(-7.0, y), to: Point2::new(7.0, y) };
    let v = guard(&square(7.0), rows(o, vec![row(0, -3.0), row(1, 3.0)]), vec![], 4.0, 0.01).unwrap();
    assert!(matches!(v, Verdict::Done { .. }), "{v:?}");
}

fn rd(min: f64, max: f64) -> reading::Reading {
    reading::Reading { min, max, max_at: Point2::new(0.0, 0.0) }
}

#[test]
fn a_piece_is_judged_by_its_least_and_largest_reading() {
    let (cap, h) = (1.68, 0.04);
    assert_eq!(judge_piece(&rd(1.0, 1.66), false, cap, h), None);
    assert_eq!(judge_piece(&rd(1.0, 1.66), true, cap, h), None);
    // The sampling reads low by at most h / 2: 1.67 + 0.02 is above the limit.
    assert_eq!(judge_piece(&rd(1.0, 1.67), false, cap, h), Some(LOAD_OVER));
    // A part above the limit of a piece with a neighbour elsewhere: over the limit.
    assert_eq!(judge_piece(&rd(0.5, 1.7), false, cap, h), Some(LOAD_OVER));
    // The first row has only the opening: a far part has no entry.
    assert_eq!(judge_piece(&rd(0.5, 1.7), true, cap, h), Some(ROWS_NO_ENTRY));
    // No point near anything cut before it: no entry, first row or not.
    assert_eq!(judge_piece(&rd(1.7, 5.0), false, cap, h), Some(ROWS_NO_ENTRY));
}
