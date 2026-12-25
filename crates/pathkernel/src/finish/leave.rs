//! Implements the leave bounds of the finish stage (#4895 step a6, design `docs/design/path-kernel-k0-rev3.md` 4.5 and 5.3; `docs/decisions/4895-leave-bound.md`, `docs/decisions/4895-convex-corner-place.md`): the rest that the finish lap meets, read as the distance to the region that the clearing tool centre swept, against the leave plus the fit tolerance outside the convex corner places and the corner rest bound plus the fit tolerance inside them; and the leave that each clearing cut keeps from the finished walls (the distance to a set is 1-Lipschitz: Rockafellar and Wets, Variational Analysis, 1998, 1.20).
//!
//! - The upper bound is read on a polyline by bisection: the true rest on a
//!   piece `a`-`b` is at most `(rest(a) + rest(b) + |ab|) / 2`, so a piece
//!   is proven within its bound, or split, or refused when it is shorter
//!   than the finest piece: a rest that cannot be shown within the bound
//!   blocks.
//! - The lower bound is exact: the least distance between each clearing
//!   segment and the edges of the lap.

use super::grid::{Grid, seg_seg};
use crate::boundary::CornerPlace;
use crate::{Loop, Point2, Region};
use camcraft_geometry::geo2d::ARC_TOL;

/// How much less than the leave (mm) a clearing cut may keep from the lap:
/// [`super::LEAVE_LOW_TOL`] (Q13) plus the arc flattening `ARC_TOL` of the
/// region that the stage receives. A concave round of the clearing region is
/// a chord polygon up to `ARC_TOL` nearer to the wall than the exact round
/// (`docs/decisions/4895-a6-leave-finish.md`, number 1, option A: a
/// recommended value that the maintainer decides).
pub const LEAVE_LOW_MARGIN: f64 = ARC_TOL + super::LEAVE_LOW_TOL;

/// The corner rest bound of one convex corner place (5.3):
/// `(leave + rho_c) / sin(theta / 2) - rho_c`; none for a place whose round
/// gives no angle.
pub(super) fn corner_bound(p: &CornerPlace, leave: f64) -> Option<f64> {
    let (rho, half) = round_of(p)?;
    let b = (leave + rho) / half.sin() - rho;
    b.is_finite().then_some(b)
}

/// The corner round rho_c of a place and the half of its interior angle
/// theta, from the vertex, the centre and the tangent points of its round.
fn round_of(p: &CornerPlace) -> Option<(f64, f64)> {
    let (v, [t0, t1]) = (p.vertex(), p.tangents());
    let rho = (p.centre().x - t0.x).hypot(p.centre().y - t0.y);
    let (la, lb) = ((t0.x - v.x).hypot(t0.y - v.y), (t1.x - v.x).hypot(t1.y - v.y));
    if !(la > 0.0 && lb > 0.0 && rho > 0.0) {
        return None;
    }
    let cos = (((t0.x - v.x) * (t1.x - v.x) + (t0.y - v.y) * (t1.y - v.y)) / (la * lb)).clamp(-1.0, 1.0);
    let half = 0.5 * cos.acos();
    (half > 0.0 && half < 0.5 * std::f64::consts::PI).then_some((rho, half))
}

/// The vertex of the lap that a place stands for: `leave / sin(theta / 2)`
/// from the place vertex on its bisector, away from the centre of its round.
pub(super) fn lap_corner(p: &CornerPlace, leave: f64) -> Option<Point2> {
    let (v, c) = (p.vertex(), p.centre());
    let (_, half) = round_of(p)?;
    let (dx, dy, l) = (v.x - c.x, v.y - c.y, (v.x - c.x).hypot(v.y - c.y));
    let d = leave / half.sin();
    (l > 0.0 && d.is_finite()).then(|| Point2::new(v.x + d * dx / l, v.y + d * dy / l))
}

/// The bound at each point: the leave plus the fit tolerance, or inside the
/// places the largest corner bound plus the fit tolerance.
pub(super) struct Bounds<'a> {
    pub base: f64,
    pub places: Vec<(&'a Region, f64)>,
}

/// The bound at a point: the value, and for a point in a place the index of
/// the place of that value and the depth of the point in it.
type At = (f64, Option<(usize, f64)>);

impl Bounds<'_> {
    /// The bound at `q`.
    pub(super) fn at(&self, q: Point2) -> At {
        let mut out: At = (self.base, None);
        for (i, (r, b)) in self.places.iter().enumerate() {
            if *b > out.0 && r.contains(q) {
                out = (*b, Some((i, crate::to_loops(q, r.loops()))));
            }
        }
        out
    }
    /// The bound on the whole piece `p`-`q` of length `len`: the place
    /// bound only when both ends are in the same place and one end lies
    /// deeper in it than `len` (then the whole piece is in it).
    fn piece(&self, p: At, q: At, len: f64) -> f64 {
        match (p.1, q.1) {
            (Some((i, dp)), Some((j, dq))) if i == j && dp.max(dq) >= len => p.0.min(q.0),
            _ => self.base,
        }
    }
}

/// The rest at `q`: 0 inside the swept region, else the distance to the
/// clearing cuts (at least the distance to the swept region when its edge
/// lies on the cuts).
pub(super) fn rest(cuts: &Grid, swept: &Region, base: f64, q: Point2) -> f64 {
    let d = cuts.dist(q);
    if d <= base || !swept.contains(q) { d } else { 0.0 }
}

/// The largest reads of a scan, and the reads made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Worst {
    pub out: f64,
    pub out_at: Option<Point2>,
    pub place: f64,
    pub reads: usize,
}

/// A breach: the place, the reading (none when not finite) and the bound.
pub(super) type Breach = (Point2, Option<f64>, f64);

/// The scan failed: a breach, or more reads than `budget`.
pub(super) enum Fail {
    Breach(Breach),
    TooLong,
}

/// Scans the polyline `pts` against `bounds` with the reading `read`; the
/// finest piece is `fine` long and at most `budget` reads are made.
pub(super) fn scan(pts: &[Point2], read: &dyn Fn(Point2) -> f64, bounds: &Bounds<'_>, fine: f64, budget: usize, w: &mut Worst) -> Result<(), Fail> {
    let note = |q: Point2, r: f64, w: &mut Worst| -> Result<At, Fail> {
        w.reads += 1;
        if w.reads > budget {
            return Err(Fail::TooLong);
        }
        let at = bounds.at(q);
        // A reading that is not a number is a breach too.
        if r.is_nan() || r > at.0 {
            return Err(Fail::Breach((q, r.is_finite().then_some(r), at.0)));
        }
        if at.1.is_some() {
            w.place = w.place.max(r);
        } else if r > w.out || w.out_at.is_none() {
            (w.out, w.out_at) = (r, Some(q));
        }
        Ok(at)
    };
    let Some(&first) = pts.first() else { return Ok(()) };
    let mut ra = read(first);
    let mut ba = note(first, ra, w)?;
    for win in pts.windows(2) {
        let b = win[1];
        let rb = read(b);
        let bb = note(b, rb, w)?;
        let mut stack = vec![(win[0], ra, ba, b, rb, bb)];
        while let Some((p, rp, bp, q, rq, bq)) = stack.pop() {
            let len = (q.x - p.x).hypot(q.y - p.y);
            let bound = bounds.piece(bp, bq, len);
            if 0.5 * (rp + rq + len) <= bound {
                continue;
            }
            let m = Point2::new(0.5 * (p.x + q.x), 0.5 * (p.y + q.y));
            let rm = read(m);
            let bm = note(m, rm, w)?;
            if len <= fine {
                return Err(Fail::Breach((m, Some(0.5 * (rp + rq + len)).filter(|r| r.is_finite()), bound)));
            }
            stack.push((p, rp, bp, m, rm, bm));
            stack.push((m, rm, bm, q, rq, bq));
        }
        (ra, ba) = (rb, bb);
    }
    Ok(())
}

/// The least distance from the clearing cuts to the lap loops, with its
/// place on the cuts: refused at the first segment nearer than `limit`. A
/// cut that leaves the lap area is refused before, whatever `limit` is
/// (`finish`, [`FINISH_UNCLEARED`](super::FINISH_UNCLEARED)).
pub(super) fn lower(cuts: &[Vec<Point2>], laps: &Grid, limit: f64) -> Result<(f64, Option<Point2>), (Point2, f64)> {
    let mut best = (f64::INFINITY, None);
    for c in cuts {
        let segs: Vec<(Point2, Point2)> = if c.len() == 1 { vec![(c[0], c[0])] } else { c.windows(2).map(|w| (w[0], w[1])).collect() };
        for (a, b) in segs {
            for (e0, e1) in laps.near(a, b, limit) {
                let d = seg_seg(a, b, e0, e1);
                if d < best.0 {
                    let at = if crate::seg_dist(a, e0, e1) <= crate::seg_dist(b, e0, e1) { a } else { b };
                    best = (d, Some(at));
                }
                if d < limit {
                    return Err((best.1.unwrap_or(a), d));
                }
            }
        }
    }
    Ok(best)
}

/// The loops as closed polylines (the first point repeated).
pub(super) fn closed<'a>(loops: impl IntoIterator<Item = &'a Loop>) -> Vec<Vec<Point2>> {
    loops.into_iter().map(Loop::points).filter(|p| !p.is_empty()).map(|p| p.iter().chain(p.first()).copied().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #4895 a6 (review of #7571): the depth test of `Bounds::piece` keeps the corner bound off a piece
    /// whose middle is outside the place. A U-shaped place: both ends of the piece are in it, the middle
    /// is in the notch (rest there is above the base bound, so the corner bound must not apply).
    #[test]
    fn a_piece_with_both_ends_in_one_place_and_its_middle_outside_gets_the_base_bound() {
        let u = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (8.0, 10.0), (8.0, 2.0), (2.0, 2.0), (2.0, 10.0), (0.0, 10.0)];
        let place = Region::new(vec![Loop::new(u.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap();
        let bounds = Bounds { base: 0.205, places: vec![(&place, 1.1)] };
        let (p, q) = (Point2::new(1.0, 9.0), Point2::new(9.0, 9.0));
        let (ap, aq) = (bounds.at(p), bounds.at(q));
        assert!(ap.1.is_some() && aq.1.is_some(), "both ends are in the place: {ap:?} {aq:?}");
        assert!(!place.contains(Point2::new(5.0, 9.0)), "the middle is outside");
        assert_eq!(bounds.piece(ap, aq, 8.0), 0.205, "no corner bound for a piece that leaves the place");
        // A piece shorter than its depth is wholly in the place: the corner bound applies.
        let r = Point2::new(1.0, 8.5);
        assert_eq!(bounds.piece(ap, bounds.at(r), 0.5), 1.1);
    }
}
