//! The new material of one stroke (#4895 step b3, design 4.3 invariant and 5.1 "new material of each stroke is at most the step"): the construction reading of the radial depth, as the distance of each point of a move to the nearest path that is cut before it (the parallel-curve distance of the shortest path map; Lee and Preparata 1984).
use super::{Arc2, HAIRPIN_LOAD, HairpinInput, Move, MoveKind, Stroke};
use crate::Point2;
use crate::verdict::{Refusal, Stage};
use std::f64::consts::TAU;

/// The refusal for the point `q` that [`over`] found.
pub(super) fn refusal(q: Point2) -> Refusal {
    Refusal::new(Stage::Hairpin, HAIRPIN_LOAD).at(q).fix("take a smaller step or another first front, or plan this pocket with another strategy")
}

/// The least room below the depth limit, as a share of the step (0.001 mm at the step 1.6): a point with less room is over the limit. It is also the least advance of the reading along a move.
const LEAST_ROOM: f64 = 1.0 / 1600.0;
/// Stop at a path this many steps away. One step is inside both depth limits (1.25 steps for a cut, 2 steps for a turn), so the point is inside its limit, and a nearer path would only make the advance longer (#8027).
const NEAR_SHARE: f64 = 1.0;

/// The distance of `q` to the arc: to its circle where the angle of `q` is in the sweep, else to the nearer end.
fn distance(a: &Arc2, q: Point2) -> f64 {
    let c = a.centre();
    let ang = (q.y - c.y).atan2(q.x - c.x);
    let delta = if a.sweep() >= 0.0 { (ang - a.start()).rem_euclid(TAU) } else { (a.start() - ang).rem_euclid(TAU) };
    if delta <= a.sweep().abs() {
        return ((q.x - c.x).hypot(q.y - c.y) - a.radius()).abs();
    }
    let (p0, p1) = (a.point(0.0), a.point(1.0));
    (q.x - p0.x).hypot(q.y - p0.y).min((q.x - p1.x).hypot(q.y - p1.y))
}

/// The first point of the arc `a` with less than `least` of room, the limit less the distance `nearest` of the point to a path. The distance to a path changes at most as fast as the length along the arc. Thus no point is over the limit from a point up to its room farther along, and the reading advances by that room (#8005: points at a fixed distance miss a load above the limit between two of them).
fn first_over(a: &Arc2, limit: f64, least: f64, nearest: impl Fn(Point2) -> f64) -> Option<Point2> {
    let len = a.len();
    let mut s = 0.0;
    loop {
        let q = a.point(if len > 0.0 { s / len } else { 0.0 });
        let room = limit - nearest(q);
        let next = s + room;
        // A room that is not a number, or too small to advance, is not a pass.
        if !(room >= least && next > s) {
            return Some(q);
        }
        if s >= len {
            return None;
        }
        s = next.min(len);
    }
}

/// The first point of the moves of a stroke of the front `front` that is farther than the depth limit of its kind of move (less [`LEAST_ROOM`]) from each path cut before it: the moves of the strokes of the earlier fronts, and the earlier moves of this stroke. None for the first front (the entry cuts what is before it). The strokes of the same front are not counted: the stroke order inside a front is not fixed.
pub(super) fn over(before: &[Stroke], front: usize, moves: &[Move], input: &HairpinInput) -> Option<Point2> {
    if front == 0 {
        return None;
    }
    for (i, m) in moves.iter().enumerate() {
        let a = m.arc();
        let limit = match m.kind() {
            MoveKind::Cut | MoveKind::Return => input.depth_limit(),
            MoveKind::Turn | MoveKind::Biarc => input.turn_depth_limit(),
        };
        // The newest paths first. A path within one step is near enough (#8027): the distance is at least the true nearest, so the advance is only shorter.
        let stop = NEAR_SHARE * input.step();
        let nearest = |q: Point2| {
            let mut best = f64::INFINITY;
            let mut see = |m: &Move| {
                let d = distance(m.arc(), q);
                if d < best {
                    best = d;
                }
                best <= stop
            };
            for m in moves.iter().take(i).rev() {
                if see(m) {
                    return best;
                }
            }
            for s in before.iter().rev().filter(|s| s.front < front) {
                for m in s.moves.iter().rev() {
                    if see(m) {
                        return best;
                    }
                }
            }
            best
        };
        let found = first_over(a, limit, LEAST_ROOM * input.step(), nearest);
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::strokes_for_retry;
    use super::*;
    use crate::Point2;

    fn arc(cx: f64, cy: f64, start: f64, sweep: f64) -> Arc2 {
        Arc2::new(Point2::new(cx, cy), 1.0, start, sweep)
    }

    fn stroke(moves: Vec<Move>) -> Stroke {
        Stroke { front: 0, branch: 0, rank: 0, rho: 12.0, diameter: 5.0, moves, join: Some((1, 0)) }
    }

    /// The reading of an almost straight move of 10 mm along Y, where the distance has one peak `top` at `at` and falls on its two sides as fast as a distance can (limit 1, least room 0.001): the Y of the point it finds.
    fn peak(top: f64, at: f64) -> Option<f64> {
        let a = Arc2::new(Point2::new(-1.0e6, 0.0), 1.0e6, 0.0, 1.0e-5);
        first_over(&a, 1.0, 1.0e-3, |q| top - (q.y - at).abs()).map(|q| q.y)
    }

    /// A peak between two points of a fixed grid is found, also when only 0.002 mm of it is above the limit; a peak that keeps the least room passes.
    #[test]
    fn a_peak_above_the_limit_is_found_at_each_place_of_the_move() {
        for i in 0..200 {
            let at = 3.0 + 0.001 * f64::from(i);
            let found = peak(1.002, at).unwrap();
            assert!((found - at).abs() < 0.01, "the peak at {at} was read at {found}");
            assert_eq!(peak(0.998, at), None, "the peak at {at} is below the limit");
        }
    }

    /// A distance that is not a number, and no path at all, are over the limit. An arc with no length has one point.
    #[test]
    fn a_distance_that_cannot_be_read_is_never_a_pass() {
        let a = arc(0.0, 0.0, 0.0, 0.5);
        assert!(first_over(&a, 1.0, 1.0e-3, |_| f64::NAN).is_some());
        assert!(first_over(&a, 1.0, 1.0e-3, |_| f64::INFINITY).is_some());
        let point = arc(0.0, 0.0, 0.3, 0.0);
        assert!(first_over(&point, 1.0, 1.0e-3, |_| 0.5).is_none());
        assert!(first_over(&point, 1.0, 1.0e-3, |_| 1.5).is_some());
    }

    /// The retry reads new material against the strokes it is given. The stroke at `prev` ends with a biarc that the retry drops when it succeeds, so a point that lies only on that biarc is new material.
    #[test]
    fn the_retry_reads_a_point_only_the_dropped_biarc_covers_as_new_material() {
        let kept = stroke(vec![Move::new(MoveKind::Cut, arc(0.0, 40.0, 0.0, 0.5)), Move::new(MoveKind::Biarc, arc(0.0, 40.0, 0.0, 0.5))]);
        let dropped = stroke(vec![Move::new(MoveKind::Cut, arc(0.0, 80.0, 0.0, 0.5)), Move::new(MoveKind::Biarc, arc(10.0, 0.0, 0.0, 0.5))]);
        let strokes = vec![kept, dropped];
        let moves = vec![Move::new(MoveKind::Cut, arc(10.0, 0.0, 0.1, 0.2))];
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        let covered = over(&strokes, 1, &moves, &input);
        assert!(covered.is_none(), "the biarc still in the stored list covers the point, read {covered:?}");
        let stored = strokes.clone();
        let view = strokes_for_retry(&strokes, 1);
        assert_eq!(strokes, stored, "the reading must not drop the stored biarc before the retry succeeds");
        let read = over(&view, 1, &moves, &input);
        assert!(read.is_some(), "a point only the dropped biarc covers is new material; the retry read {read:?}");
        let q = read.unwrap();
        let on_biarc = (q.x - 10.0).hypot(q.y);
        assert!((on_biarc - 1.0).abs() < 1.0e-6, "the new-material point lies on the dropped biarc, got {q:?}");
        assert_eq!(view[0].moves().last().map(Move::kind), Some(MoveKind::Biarc), "only the stroke the retry follows loses its biarc");
        assert_ne!(view[1].moves().last().map(Move::kind), Some(MoveKind::Biarc));
    }

    /// The newest stroke is beyond one step and beyond the limit. An older stroke lies on the point. A scan that stops at the first path refuses a point the plan still covers.
    #[test]
    fn an_older_path_within_the_limit_covers_a_point_the_newest_path_misses() {
        let older = stroke(vec![Move::new(MoveKind::Cut, arc(10.0, 0.0, 0.0, 0.5))]);
        let newest = stroke(vec![Move::new(MoveKind::Cut, arc(0.0, 80.0, 0.0, 0.5))]);
        let moves = vec![Move::new(MoveKind::Cut, arc(10.0, 0.0, 0.1, 0.2))];
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        assert!(over(&[older, newest.clone()], 1, &moves, &input).is_none(), "the older path is within the limit");
        assert!(over(&[newest], 1, &moves, &input).is_some(), "a path beyond the limit does not cover the point");
    }
}
