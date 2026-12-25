//! Implements the branch order and the cut locus ends of the edge-walking fronts (#4895 step b2, design `docs/design/path-kernel-k0-rev3.md` 4.2 "The branch split" and 7.3 row b2): where a front splits at an island, the branch with the wider passage is cut first, then the nearer branch, then the lower polar angle about S (`docs/decisions/4895-branch-order.md`); and the points where the two sides meet.
use crate::distance::{DistanceField, End};
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{Point2, near};
use std::f64::consts::TAU;

/// Refusal reason: a cut locus end of a front that does not meet exactly one other end.
pub const CUT_END_UNPAIRED: &str = "a front has an end at the cut locus that does not meet exactly one other end: the two sides of the island cannot be told";
/// Refusal reason: a branch of a front that has no pieces.
pub const EMPTY_BRANCH: &str = "a front has a branch with no pieces: its width and start cannot be told";
/// Two widths, or two distances to S, within this (mm) are equal (Q17, "within the tolerance"): the flattening tolerance of the region, `ARC_TOL` (5 um), as two mirror sides of a flattened wall differ by that much (`docs/decisions/4895-b2-branch-order.md`).
pub const TIE_TOL: f64 = camcraft_geometry::geo2d::ARC_TOL;

#[derive(Clone, Debug, PartialEq)]
pub struct RankedBranch {
    branch: usize,
    width: f64,
    start: Point2,
}
impl RankedBranch {
    #[must_use]
    pub fn branch(&self) -> usize {
        self.branch
    }
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }
    #[must_use]
    pub fn start(&self) -> Point2 {
        self.start
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrontOrder {
    rho: f64,
    ranked: Vec<RankedBranch>,
}
impl FrontOrder {
    #[must_use]
    pub fn rho(&self) -> f64 {
        self.rho
    }
    #[must_use]
    pub fn ranked(&self) -> &[RankedBranch] {
        &self.ranked
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutEnd {
    at: Point2,
    front: usize,
    ranks: [usize; 2],
}
impl CutEnd {
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    #[must_use]
    pub fn front(&self) -> usize {
        self.front
    }
    #[must_use]
    pub fn ranks(&self) -> [usize; 2] {
        self.ranks
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BranchOrder {
    fronts: Vec<FrontOrder>,
    cut_ends: Vec<CutEnd>,
}
impl BranchOrder {
    #[must_use]
    pub fn fronts(&self) -> &[FrontOrder] {
        &self.fronts
    }
    #[must_use]
    pub fn cut_ends(&self) -> &[CutEnd] {
        &self.cut_ends
    }
}

/// One branch of a front, as the order reads it.
struct Cand {
    index: usize,
    width: f64,
    start: Point2,
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The polar angle of `q` about `s`, in [0, 2 pi). A point within [`TIE_TOL`] under the axis of the angle 0 is on that axis, so rounding does not take it to 2 pi (#8100).
fn polar(s: Point2, q: Point2) -> f64 {
    let a = (q.y - s.y).atan2(q.x - s.x).rem_euclid(TAU);
    if (TAU - a) * dist(q, s) <= TIE_TOL { 0.0 } else { a }
}

/// True when the point `a` goes before `b`: the nearer to S; at the same distance the lower polar angle about S. None when the two are one place within [`TIE_TOL`] (#8100, `docs/decisions/8100-branch-order-ties.md`).
fn goes_first(a: Point2, b: Point2, s: Point2) -> Option<bool> {
    let (da, db) = (dist(a, s), dist(b, s));
    if (da - db).abs() > TIE_TOL {
        return Some(da < db);
    }
    let (pa, pb) = (polar(s, a), polar(s, b));
    ((pa - pb).abs() * da.min(db) > TIE_TOL).then_some(pa < pb)
}

/// The start of a branch: of its two ends `a` and `z`, the one that goes first and is not at the cut locus (`a`, if both are, or if the two are one place).
fn start_of([(ea, a), (ez, z)]: [(End, Point2); 2], s: Point2) -> Point2 {
    match (ea == End::CutLocus, ez == End::CutLocus) {
        (true, false) => z,
        (false, false) if goes_first(z, a, s) == Some(true) => z,
        _ => a,
    }
}

/// True when `a` is cut before `b`: the wider passage; at the same width
/// the start nearer to S; then the lower polar angle about S; then the
/// lower index (`docs/decisions/4895-branch-order.md`, Q17).
fn before(a: &Cand, b: &Cand, s: Point2) -> bool {
    if (a.width - b.width).abs() > TIE_TOL {
        return a.width > b.width;
    }
    goes_first(a.start, b.start, s).unwrap_or(a.index < b.index)
}

/// The candidates in cut order. A selection, not a sort: a tolerance is no
/// total order, and a sort may not take one.
fn rank(mut left: Vec<Cand>, s: Point2) -> Vec<Cand> {
    let mut out = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let mut best = 0;
        for i in 1..left.len() {
            if before(&left[i], &left[best], s) {
                best = i;
            }
        }
        out.push(left.remove(best));
    }
    out
}

/// The cut locus ends of one front, each pair of ends at one point as one
/// [`CutEnd`]. `ends` is the rank of the branch and the point of each end.
fn pair(front: usize, ends: &[(usize, Point2)]) -> Result<Vec<CutEnd>, Refusal> {
    let mut used = vec![false; ends.len()];
    let mut out = Vec::new();
    for i in 0..ends.len() {
        if used[i] {
            continue;
        }
        let mates: Vec<usize> = (0..ends.len()).filter(|&j| j != i && !used[j] && near(ends[i].1, ends[j].1)).collect();
        let [j] = mates[..] else {
            return Err(Refusal::new(Stage::Order, CUT_END_UNPAIRED).at(ends[i].1));
        };
        (used[i], used[j]) = (true, true);
        out.push(CutEnd { at: ends[i].1, front, ranks: [ends[i].0.min(ends[j].0), ends[i].0.max(ends[j].0)] });
    }
    Ok(out)
}

/// The branch order stage (4): for each front, its branches in cut order
/// (branch A first), and the cut locus ends where two branches meet. Pure in
/// the field. The width of a branch is the straight distance between its two
/// ends (0 for a closed branch), its start is the end nearer to S that is not at the cut locus (the lower polar angle about S at the same distance; the first end, if both are at the cut locus).
pub fn branch_order(field: &DistanceField) -> Result<Verdict<BranchOrder>, Refusal> {
    let (s, mut fronts, mut cut_ends) = (field.at(), Vec::new(), Vec::new());
    for (k, front) in field.fronts().iter().enumerate() {
        let mut cands = Vec::new();
        let mut tips: Vec<(usize, End, Point2)> = Vec::new();
        for (index, b) in front.branches().iter().enumerate() {
            let (Some(first), Some(last)) = (b.pieces().first(), b.pieces().last()) else {
                return Err(Refusal::new(Stage::Order, EMPTY_BRANCH));
            };
            let (a, z) = (first.point(0.0), last.point(1.0));
            // A branch starts on a wall and ends at the cut locus: the start is the nearer of the ends that are not at the cut locus.
            let (ea, ez) = b.ends().map_or((End::Wall, End::Wall), |e| (e[0], e[1]));
            cands.push(Cand { index, width: dist(a, z), start: start_of([(ea, a), (ez, z)], s) });
            if b.ends().is_some() {
                tips.extend([(index, ea, a), (index, ez, z)]);
            }
        }
        let ranked = rank(cands, s);
        let ends: Vec<(usize, Point2)> = tips
            .into_iter()
            .filter(|t| t.1 == End::CutLocus)
            .filter_map(|(index, _, at)| ranked.iter().position(|c| c.index == index).map(|r| (r, at)))
            .collect();
        cut_ends.extend(pair(k, &ends)?);
        let ranked = ranked.into_iter().map(|c| RankedBranch { branch: c.index, width: c.width, start: c.start }).collect();
        fronts.push(FrontOrder { rho: front.rho(), ranked });
    }
    Ok(Verdict::done(BranchOrder { fronts, cut_ends }))
}

#[cfg(test)]
mod tests {
    //! #4895 step b2: the tie rules of the order, the refusal of a cut end that cannot be paired, and the refusal of an empty branch.
    use super::*;
    use crate::distance::{About, Branch, Front, Piece};

    fn cand(index: usize, width: f64, x: f64, y: f64) -> Cand {
        Cand { index, width, start: Point2::new(x, y) }
    }
    fn order(c: Vec<Cand>) -> Vec<usize> {
        rank(c, Point2::new(0.0, 0.0)).iter().map(|c| c.index).collect()
    }

    #[test]
    fn the_wider_passage_goes_first_then_the_nearer_start_then_the_lower_polar_angle() {
        assert_eq!(order(vec![cand(0, 30.0, 1.0, 1.0), cand(1, 40.0, 9.0, 9.0)]), [1, 0]);
        // Widths equal within the tolerance: the start nearer to S.
        assert_eq!(order(vec![cand(0, 30.0, 5.0, 0.0), cand(1, 30.0 + TIE_TOL / 2.0, 3.0, 0.0)]), [1, 0]);
        // Widths and distances equal: the lower polar angle (a start at the negative y is at 270 deg, not -90).
        assert_eq!(order(vec![cand(0, 30.0, 0.0, -4.0), cand(1, 30.0, 4.0, 0.0)]), [1, 0]);
        assert_eq!(order(vec![cand(0, 30.0, 0.0, 4.0), cand(1, 30.0, 4.0, 0.0)]), [1, 0]);
        // All equal: the lower index.
        assert_eq!(order(vec![cand(1, 30.0, 4.0, 0.0), cand(0, 30.0, 4.0, 0.0)]), [0, 1]);
        // Three branches are all ranked.
        assert_eq!(order(vec![cand(0, 10.0, 1.0, 0.0), cand(1, 30.0, 1.0, 0.0), cand(2, 20.0, 1.0, 0.0)]), [1, 2, 0]);
    }

    /// #8100: a value that moves by 1e-12 mm does not change a tie.
    #[test]
    fn rounding_changes_no_tie_of_the_order_or_of_the_start() {
        let (s, e) = (Point2::new(0.0, 0.0), 1e-12);
        for d in [-e, 0.0, e] {
            // One place within the tolerance: the lower index, also where the angle goes from 0 to 2 pi.
            assert_eq!(order(vec![cand(1, 30.0, 4.0, d), cand(0, 30.0, 4.0, 0.0)]), [0, 1], "{d:e}");
            // A start on the axis of the angle 0 is before a start at 90 deg.
            assert_eq!(order(vec![cand(0, 30.0, 0.0, 4.0), cand(1, 30.0, 4.0, d)]), [1, 0], "{d:e}");
            // The two ends of a branch at one distance from S: the lower polar angle, for each direction of the branch.
            let (up, down) = (Point2::new(4.0 + d, 3.0), Point2::new(4.0, -3.0));
            for ends in [[up, down], [down, up]] {
                assert_eq!(start_of(ends.map(|q| (End::Wall, q)), s), up, "{d:e}");
            }
        }
        // Past the tolerance, the nearer end is the start. An end at the cut locus is no start while the other end is on a wall.
        let (near, far) = (Point2::new(4.0, -3.0), Point2::new(4.1, 3.0));
        assert_eq!(start_of([(End::Wall, far), (End::Wall, near)], s), near);
        assert_eq!(start_of([(End::CutLocus, near), (End::Wall, far)], s), far);
        assert_eq!(start_of([(End::Wall, far), (End::CutLocus, near)], s), far);
        assert_eq!(start_of([(End::CutLocus, far), (End::CutLocus, near)], s), far);
    }

    #[test]
    fn a_cut_end_without_exactly_one_mate_is_refused_by_name() {
        let a = Point2::new(1.0, 2.0);
        let ok = pair(3, &[(1, a), (0, Point2::new(1.0 + KERNEL_HALF, 2.0)), (0, Point2::new(9.0, 9.0)), (1, Point2::new(9.0, 9.0))]).unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!((ok[0].front(), ok[0].ranks()), (3, [0, 1]));
        for bad in [vec![(0, a)], vec![(0, a), (1, a), (1, a)]] {
            let e = pair(0, &bad).unwrap_err();
            assert_eq!((e.stage(), e.reason(), e.place()), (Stage::Order, CUT_END_UNPAIRED, Some(a)));
        }
    }

    #[test]
    fn an_empty_branch_is_refused_by_name() {
        let s = Point2::new(0.0, 0.0);
        let full = Piece::new_for_test(s, 2.0, 0.0, TAU, About::Seed);
        let only_empty = DistanceField::from_fronts_for_test(s, vec![Front::new_for_test(2.0, vec![Branch::new_for_test(Vec::new(), None)])]);
        let mixed = DistanceField::from_fronts_for_test(
            s,
            vec![Front::new_for_test(2.0, vec![Branch::new_for_test(vec![full], None), Branch::new_for_test(Vec::new(), None)])],
        );
        for field in [&only_empty, &mixed] {
            let e = branch_order(field).unwrap_err();
            assert_eq!((e.stage(), e.reason(), e.place()), (Stage::Order, EMPTY_BRANCH, None));
        }
    }

    const KERNEL_HALF: f64 = crate::KERNEL_TOL / 2.0;
}
