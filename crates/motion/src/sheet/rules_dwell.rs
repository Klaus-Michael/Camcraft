//! The corner rule's dwell (#5053): where the torch stands still at each
//! ruled corner of one stretch. [`super::rules_apply::split_dwelling`]
//! splits the cut there.
//!
//! Provenance: see `super::rules` (SheetCam's plasma manual, behaviour
//! only: the corner rule may pause at the corner). The bisector point is
//! plain plane geometry. Our own code.

use crate::geo2d::Point2;

use super::rules::PathRules;
use super::rules_apply::{corners, Stretch, SPLIT_EPS};

/// The dwells of the corner rule (#5053) on one stretch: the arc length
/// of each ruled corner, met first on the ride, and the dwell. A corner
/// with a corner loop (#4584) has no one point to stand at: `Err` names
/// it.
pub fn corner_dwells(r: &PathRules, st: &Stretch) -> Result<Vec<(f64, f64)>, Point2> {
    let Some((c, w)) = r.corner.as_ref().and_then(|c| c.dwell.map(|w| (c, w))) else {
        return Ok(Vec::new());
    };
    // Whole ms: the records state no finer time.
    let w = (w * 1000.0).round() / 1000.0;
    let (r0, r1) = st.ride;
    let mut out = Vec::new();
    for (v, ang) in corners(st.nominal, st.closed) {
        if ang >= c.angle {
            continue;
        }
        if st.closed && !st.detours.is_empty() {
            return Err(v);
        }
        let Some(s) = bisector_point(st, v, (r0, r1)) else { continue };
        // A lap before may meet the corner first (a seam past it).
        let first = if st.closed && st.lap > 0.0 && s - st.lap >= r0 - SPLIT_EPS { s - st.lap } else { s };
        out.push((first, w));
    }
    Ok(out)
}

/// The arc length where the cut turns round the corner `v`: every point
/// of a round join stands one kerf radius from `v`, so `v`'s own nearest
/// point is not one point. The join (or the sharp vertex of a corner cut
/// from inside) is symmetric about the corner's bisector: project the
/// two bisector points that stand as far from `v` as the cut does, and
/// keep the nearer.
fn bisector_point(st: &Stretch, v: Point2, range: (f64, f64)) -> Option<f64> {
    let (s0, d0) = st.project(v, range)?;
    let n = st.nominal.len();
    let i = st.nominal.iter().position(|q| *q == v)?;
    let (p, q) = (st.nominal[(i + n - 1) % n], st.nominal[(i + 1) % n]);
    let unit = |a: Point2| {
        let l = (a.x - v.x).hypot(a.y - v.y);
        Point2::new((a.x - v.x) / l, (a.y - v.y) / l)
    };
    let (a, b) = (unit(p), unit(q));
    let (bx, by) = (a.x + b.x, a.y + b.y);
    let bl = bx.hypot(by);
    if bl <= 1e-9 || d0 <= SPLIT_EPS {
        return Some(s0);
    }
    [1.0, -1.0]
        .into_iter()
        .filter_map(|k| st.project(Point2::new(v.x + k * d0 * bx / bl, v.y + k * d0 * by / bl), range))
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(s, _)| s)
}
