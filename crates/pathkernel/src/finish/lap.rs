//! Implements the lap walk of the finish stage (#4895 step a6, design `docs/design/path-kernel-k0-rev3.md` 4.5): one closed lap on a loop of the cutter-centre area at leave 0, from the middle of one edge, around the whole loop, back to that point and on by the overlap (the contour-parallel finish pass of Held, On the Computational Geometry of Pocket Machining, 1991).
//!
//! - A lap starts at the middle of an edge, so that its direction there is
//!   the direction of that edge: the lead into it is tangent.
//! - The lead out leaves where the overlap ends, tangent to the edge that
//!   the lap arrives on.

use crate::{KERNEL_TOL, Point2};

/// One candidate start: the index of the edge and the distance of its
/// middle from the point that the tool comes from.
pub(super) fn starts(lp: &[Point2], from: Point2, min_len: f64) -> Vec<usize> {
    let n = lp.len();
    let mut out: Vec<(f64, usize)> = (0..n)
        .filter_map(|i| {
            let (a, b) = (lp[i], lp[(i + 1) % n]);
            let len = (b.x - a.x).hypot(b.y - a.y);
            (len > min_len).then(|| ((0.5 * (a.x + b.x) - from.x).hypot(0.5 * (a.y + b.y) - from.y), i))
        })
        .collect();
    out.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    out.into_iter().map(|(_, i)| i).collect()
}

/// The unit direction from `a` to `b` (none for a zero edge).
pub(super) fn unit(a: Point2, b: Point2) -> Option<Point2> {
    let l = (b.x - a.x).hypot(b.y - a.y);
    (l > KERNEL_TOL).then(|| Point2::new((b.x - a.x) / l, (b.y - a.y) / l))
}

/// The lap on the loop `lp` from the middle of the edge `i`: the points from
/// the start, around the loop, back to the start and on by `overlap`; with
/// the start, its direction, and the direction of arrival at the end.
pub(super) struct Walk {
    pub pts: Vec<Point2>,
    pub start: Point2,
    pub t_start: Point2,
    pub t_end: Point2,
}

/// The walk from the middle of the edge `i`; none for a zero edge.
pub(super) fn walk(lp: &[Point2], i: usize, overlap: f64) -> Option<Walk> {
    let n = lp.len();
    let (a, b) = (lp[i], lp[(i + 1) % n]);
    let t_start = unit(a, b)?;
    let start = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
    let mut pts = Vec::with_capacity(n + 2);
    pts.push(start);
    pts.extend((1..=n).map(|k| lp[(i + k) % n]));
    pts.push(start);
    // The overlap: on from the start along the loop.
    let (mut left, mut at, mut k, mut t_end) = (overlap, start, i + 1, t_start);
    let mut guard = 0_usize;
    while left > 0.0 && guard <= 2 * n {
        let next = lp[k % n];
        let d = (next.x - at.x).hypot(next.y - at.y);
        if let Some(u) = unit(at, next) {
            t_end = u;
        }
        if d >= left {
            let q = Point2::new(at.x + left * t_end.x, at.y + left * t_end.y);
            pts.push(q);
            break;
        }
        pts.push(next);
        (left, at, k, guard) = (left - d, next, k + 1, guard + 1);
    }
    if guard > 2 * n {
        return None;
    }
    Some(Walk { pts, start, t_start, t_end })
}
