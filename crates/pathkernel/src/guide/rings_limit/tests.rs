//! The completeness guard of the offset rings (#4895 step c1): the area that
//! the opening and the rings leave uncut makes the verdict incomplete, with
//! the gap named; the level sets always cover, so only a set with a ring
//! missing reaches it.

use super::*;
use crate::Loop;

fn square(s: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(-s, -s), p(s, -s), p(s, s), p(-s, s)]).unwrap()]).unwrap()
}

fn rings(opening: Opening, rings: Vec<Ring>) -> LimitedRings {
    LimitedRings { opening, rings, worst: 0.0, resolution: 0.0 }
}

#[test]
fn an_area_that_nothing_covers_is_an_incomplete_verdict_with_its_gap() {
    let o = Opening::new(Point2::new(0.0, 0.0), 0.0).unwrap();
    let v = guard(&square(10.0), rings(o, vec![]), vec![], 4.0, 0.01).unwrap();
    let Verdict::Incomplete { gaps, .. } = v else { panic!("incomplete: {v:?}") };
    let area: f64 = gaps.list().iter().map(|g| g.area_mm2()).sum();
    // The square of 400 mm2 less the disc of radius 4 about S (50.3 mm2).
    assert!((area - (400.0 - std::f64::consts::PI * 16.0)).abs() < 1.0, "gap area {area}");
}

#[test]
fn the_cleared_opening_covers_its_disc() {
    // Opening radius 6 about S: the stock within 10 of S is cleared; a square
    // of half side 7 has its corners (up to 9.9 from S) inside: covered.
    let o = Opening::new(Point2::new(0.0, 0.0), 6.0).unwrap();
    assert!(matches!(guard(&square(7.0), rings(o, vec![]), vec![], 4.0, 0.01).unwrap(), Verdict::Done { .. }));
}

fn rd(min: f64, max: f64) -> reading::Reading {
    reading::Reading { min, max, max_at: Point2::new(0.0, 0.0) }
}

#[test]
fn a_ring_is_judged_by_its_least_and_largest_reading() {
    let (cap, h) = (1.68, 0.04);
    // Within the limit, the sampling added (1.66 + 0.02 = 1.68 is not above).
    assert_eq!(judge_ring(&rd(1.0, 1.66), false, cap, h), None);
    assert_eq!(judge_ring(&rd(1.0, 1.66), true, cap, h), None);
    // A part above the limit of a ring that has a partner elsewhere: over the limit.
    assert_eq!(judge_ring(&rd(0.5, 1.7), false, cap, h), Some(LOAD_OVER));
    // The deepest ring has only the opening: a far part has no opening.
    assert_eq!(judge_ring(&rd(0.5, 1.7), true, cap, h), Some(RINGS_NO_OPENING));
    // No point of a ring near anything cut before it: no opening, deepest or not.
    assert_eq!(judge_ring(&rd(1.7, 5.0), false, cap, h), Some(RINGS_NO_OPENING));
    assert_eq!(judge_ring(&rd(1.7, 5.0), true, cap, h), Some(RINGS_NO_OPENING));
}
