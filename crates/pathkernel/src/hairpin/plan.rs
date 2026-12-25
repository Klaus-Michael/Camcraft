//! The plan of the hairpin stage and its last reading (#7990, #4895 step b3): each stroke is read one more time against the paths that are in the final plan. The reading is the parallel-curve distance of `load.rs` (Lee and Preparata 1984). [`HairpinPlan::checked`] is the only way to make a plan, thus no plan leaves the stage without the reading.
use super::{HairpinInput, Stroke, load};
use crate::verdict::Refusal;

/// The output of the stage: the strokes, branch A first (by rank, then by front). The list is not a cut order: the rank of a branch can change from front to front, so a stroke can be in the list before a stroke of the front before it, and a cut in the order of the list can take two steps of new material. The link stage (b4) orders the strokes: a stroke of a front is cut only after the strokes of the fronts before it (the new material of each stroke is read in that order; law `hairpin_load`, `docs/decisions/7937-hairpin-list-order.md`).
#[derive(Clone, Debug, PartialEq)]
pub struct HairpinPlan {
    strokes: Vec<Stroke>,
}

impl HairpinPlan {
    #[must_use]
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// The plan of the strokes, in the order they were made. Refused ([`super::HAIRPIN_LOAD`]) when a move takes more new material than its depth limit over the strokes of this list: a stroke was accepted against the strokes of its time, and a later retry can drop the biarc that it was near to.
    pub(super) fn checked(mut strokes: Vec<Stroke>, input: &HairpinInput) -> Result<Self, Refusal> {
        if let Some(q) = strokes.iter().find_map(|s| load::over(&strokes, s.front(), s.moves(), input)) {
            return Err(load::refusal(q));
        }
        strokes.sort_by_key(|s| (s.rank(), s.front()));
        Ok(Self { strokes })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fit::Done;
    use super::super::{Arc2, HAIRPIN_LOAD, Move, MoveKind, retry};
    use super::*;
    use crate::Point2;

    fn arc(cx: f64, start: f64, sweep: f64) -> Arc2 {
        Arc2::new(Point2::new(cx, 0.0), 1.0, start, sweep)
    }

    /// A stroke of the front 0: a cut about `cut` and a biarc about `biarc`, onto the branch `branch` of the front 1.
    fn joined(branch: usize, cut: f64, biarc: f64) -> Stroke {
        let moves = vec![Move::new(MoveKind::Cut, arc(cut, 0.0, 0.5)), Move::new(MoveKind::Biarc, arc(biarc, 0.0, 0.5))];
        Stroke { front: 0, branch, rank: branch, rho: 12.0, diameter: 5.0, moves, join: Some((1, branch)) }
    }

    /// The branch `branch` of the front 1 retries: one cut about `cut`, fitted only when the reading of the stage finds no new material above the limit.
    fn retried(strokes: &mut Vec<Stroke>, branch: usize, cut: f64, input: &HairpinInput) -> Result<(), Refusal> {
        let moves = vec![Move::new(MoveKind::Cut, arc(cut, 0.1, 0.2))];
        let done = retry(strokes, branch, |before| match load::over(before, 1, &moves, input) {
            Some(q) => Err(load::refusal(q)),
            None => Ok(Done { diameter: 5.0, moves: moves.clone(), join: None, at: Point2::new(0.0, 0.0) }),
        })?;
        strokes.push(Stroke { front: 1, branch, rank: branch, rho: 13.6, diameter: done.diameter, moves: done.moves, join: None });
        Ok(())
    }

    /// Two branches: the first retry of the front 1 passes because of the biarc of the other stroke, then the second retry drops that biarc. The first stroke is then too far from each path of the final plan.
    #[test]
    fn a_stroke_accepted_against_a_biarc_that_a_later_retry_drops_is_refused() {
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        let mut strokes = vec![joined(0, 40.0, 60.0), joined(1, 80.0, 100.0)];
        retried(&mut strokes, 0, 100.0, &input).unwrap();
        assert!(HairpinPlan::checked(strokes.clone(), &input).is_ok(), "the biarc of the other stroke is still in the plan");
        retried(&mut strokes, 1, 80.0, &input).unwrap();
        let e = HairpinPlan::checked(strokes, &input).unwrap_err();
        assert_eq!(e.reason(), HAIRPIN_LOAD);
        let q = e.place().unwrap();
        assert!(((q.x - 100.0).hypot(q.y) - 1.0).abs() < 1.0e-6, "the point is on the first stroke, over the dropped biarc: {q:?}");
        assert!(e.fix_text().is_some());
    }

    /// The retry gives its reading the list without the biarc that it drops. A retry that passes keeps exactly that list, and a retry that is refused changes nothing.
    #[test]
    fn the_retry_reads_the_list_that_it_keeps() {
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        let stored = vec![joined(0, 40.0, 60.0), joined(1, 80.0, 100.0)];
        let mut strokes = stored.clone();
        let e = retried(&mut strokes, 1, 100.0, &input).unwrap_err();
        assert_eq!(e.reason(), HAIRPIN_LOAD, "only the biarc that the retry drops is near to this cut");
        assert_eq!(strokes, stored, "a refused retry drops nothing");
        retried(&mut strokes, 1, 80.0, &input).unwrap();
        assert_eq!(strokes[0], stored[0], "the biarc of the other stroke stays");
        assert_eq!((strokes[1].moves(), strokes[1].join()), (&stored[1].moves()[..1], None));
    }
}
