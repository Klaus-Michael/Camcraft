//! A front branch as a run in the climb direction, and the front `d` behind it (#4895 step b3; the parallel curve along the shortest paths, design 4.3: a point `d` behind a front point is on the shortest path to it, so its arc has the same centre and a radius `d` smaller).
use super::{Arc2, HAIRPIN_DIRECTION};
use crate::Point2;
use crate::distance::Branch;
use crate::verdict::{Refusal, Stage};

/// The oriented arcs of one branch, each turning counter-clockwise about its centre, with the length at the start of each arc.
#[derive(Clone, Debug)]
pub(super) struct Run {
    arcs: Vec<Arc2>,
    cum: Vec<f64>,
}

fn unit(a: f64) -> (f64, f64) {
    (a.cos(), a.sin())
}

impl Run {
    /// The branch in the climb direction. Refused ([`HAIRPIN_DIRECTION`]) when its pieces do not all turn the same way.
    pub(super) fn new(b: &Branch) -> Result<Self, Refusal> {
        let pieces = b.pieces();
        Self::from_arcs(pieces.iter().map(|p| Arc2::new(p.centre(), p.radius(), p.start(), p.sweep())).collect())
    }

    /// The arcs of a branch in the climb direction. Refused ([`HAIRPIN_DIRECTION`]) when they do not all turn the same way.
    pub(super) fn from_arcs(mut arcs: Vec<Arc2>) -> Result<Self, Refusal> {
        let (pos, neg) = (arcs.iter().filter(|a| a.sweep > 0.0).count(), arcs.iter().filter(|a| a.sweep < 0.0).count());
        if pos > 0 && neg > 0 {
            return Err(Refusal::new(Stage::Hairpin, HAIRPIN_DIRECTION).at(arcs.first().map_or(Point2::new(0.0, 0.0), |a| a.point(0.0))));
        }
        if neg > 0 {
            arcs = arcs.into_iter().rev().map(Arc2::reversed).collect();
        }
        let mut cum = Vec::with_capacity(arcs.len() + 1);
        let mut at = 0.0;
        for a in &arcs {
            cum.push(at);
            at += a.len();
        }
        cum.push(at);
        Ok(Self { arcs, cum })
    }

    /// The length of the front branch.
    pub(super) fn total(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0)
    }

    /// The arc that holds the length `s` (clamped to the run), and the angle there.
    fn locate(&self, s: f64) -> Option<(usize, f64)> {
        let n = self.arcs.len();
        let s = s.clamp(0.0, self.total());
        let i = self.cum.partition_point(|c| *c <= s).saturating_sub(1).min(n.checked_sub(1)?);
        let (a, c0) = (self.arcs.get(i)?, *self.cum.get(i)?);
        let share = if a.len() > 0.0 { (s - c0) / a.len() } else { 0.0 };
        Some((i, a.start + share.clamp(0.0, 1.0) * a.sweep))
    }

    /// The radius of the front at the length `s`.
    pub(super) fn radius(&self, s: f64) -> Option<f64> {
        self.locate(s).and_then(|(i, _)| self.arcs.get(i)).map(|a| a.radius)
    }

    /// The point of the front `back` behind the front at the length `s`: the same centre, the radius `back` smaller. None where the radius would not stay above `least`.
    pub(super) fn behind(&self, s: f64, back: f64, least: f64) -> Option<Point2> {
        let (i, ang) = self.locate(s)?;
        let a = self.arcs.get(i)?;
        let r = a.radius - back;
        (r > least).then(|| {
            let (c, sn) = unit(ang);
            Point2::new(a.centre.x + r * c, a.centre.y + r * sn)
        })
    }

    /// The outward unit direction and the centre at the length `s`.
    pub(super) fn frame(&self, s: f64) -> Option<(Point2, f64)> {
        let (i, ang) = self.locate(s)?;
        Some((self.arcs.get(i)?.centre, ang))
    }

    /// The arcs of the front `back` behind between the lengths `s0 < s1`, in the climb direction. None where a radius would not stay above `least`.
    pub(super) fn slice(&self, s0: f64, s1: f64, back: f64, least: f64) -> Option<Vec<Arc2>> {
        let mut out = Vec::new();
        for (a, c0) in self.arcs.iter().zip(&self.cum) {
            let len = a.len();
            let (lo, hi) = (s0.max(*c0), s1.min(c0 + len));
            if hi <= lo || len <= 0.0 {
                continue;
            }
            let r = a.radius - back;
            if r <= least {
                return None;
            }
            let (t0, t1) = ((lo - c0) / len, (hi - c0) / len);
            out.push(Arc2::new(a.centre, r, a.start + t0 * a.sweep, (t1 - t0) * a.sweep));
        }
        Some(out)
    }

    /// The length at which `q` lies on this run (within `tol`), if it does.
    pub(super) fn find(&self, q: Point2, tol: f64) -> Option<f64> {
        for (a, c0) in self.arcs.iter().zip(&self.cum) {
            let (dx, dy) = (q.x - a.centre.x, q.y - a.centre.y);
            if (dx.hypot(dy) - a.radius).abs() > tol || a.sweep == 0.0 {
                continue;
            }
            let t = ((dy.atan2(dx) - a.start) / a.sweep).rem_euclid(std::f64::consts::TAU / a.sweep.abs());
            if t <= 1.0 + tol / a.radius.max(tol) {
                return Some(c0 + t.min(1.0) * a.len());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(sweep: f64) -> Arc2 {
        Arc2::new(Point2::new(0.0, 0.0), 10.0, 0.0, sweep)
    }

    #[test]
    fn a_run_whose_arcs_turn_both_ways_is_refused_by_name() {
        let e = Run::from_arcs(vec![arc(0.5), arc(-0.5)]).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Hairpin, HAIRPIN_DIRECTION));
    }

    #[test]
    fn a_clockwise_run_is_turned_into_the_climb_direction() {
        let r = Run::from_arcs(vec![Arc2::new(Point2::new(0.0, 0.0), 10.0, 1.0, -0.5), Arc2::new(Point2::new(0.0, 0.0), 10.0, 0.5, -0.5)]).unwrap();
        assert!(r.arcs.iter().all(|a| a.sweep > 0.0));
        assert!((r.arcs[0].start - 0.0).abs() < 1e-12 && (r.total() - 10.0).abs() < 1e-12);
    }
}
