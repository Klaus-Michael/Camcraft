//! The spacing measure of Rotary Guided (#6461): the gap between two
//! neighbouring passes at the grid stations, on the ball centres and
//! on the PART.
//!
//! The centre gap (normal to each pass) keeps the cusp near `h` (the
//! small-cusp form, #5907) only where the ground between the passes
//! is flat or convex under the ball: the
//! scallop law `step = sqrt(8 r h)` is flat ground's. Where the ground
//! folds concavely ACROSS the passes - a steep screw's twisted flats
//! are saddles, about 2.4 mm across at mid-flat on the #6462 screw -
//! the valley between two balls stands below their chord, and two
//! centres a stepover apart leave several times the cusp there. So
//! each station also reads the ridge: from each pass's centre `c` to
//! the other pass's nearest point `o` (a quadratic through its centres
//! at three grid stations; on a twisted flank that point stands off
//! `c`'s station), the part point `s` nearest their midpoint is the
//! valley, and the nearer ball leaves `min(|s - c|, |s - o|) - r` of
//! it. That is said as the gap `g` that leaves the same on flat
//! ground, `(g / 2)^2 + (r + margin)^2 = min(|s - c|, |s - o|)^2`
//! (`margin` the push-out's chord margin). It counts only where it
//! stands past `|o - c|` - where the ground asks more than flat
//! ground's - so flat and convex ground keep the centre gap bit for
//! bit. As the passes close up the midpoint's nearest point becomes a
//! contact of one of the balls, so the read always falls to the gap.
//!
//! Provenance: two-sphere scallop geometry, a quadratic through three
//! stations and a golden-section search, all textbook; our own
//! composition. No vendor material consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::Point3;

use super::rotary_guided_family::{Field, Row};

/// How far, mm, the ridge read must stand past the centres' own gap
/// to count: within it the ground is flat to the push-out's precision,
/// and the gap stands as measured, bit for bit.
const DEEP: f64 = 1e-6;

/// The tangent of a row at station `j` (central where it can be).
fn tangent(a: &Row, j: usize) -> Point3 {
    let here = a[j].unwrap_or(Point3::ZERO);
    let back = j.checked_sub(1).and_then(|i| a[i]).unwrap_or(here);
    let ahead = a.get(j + 1).copied().flatten().unwrap_or(here);
    ahead - back
}

/// The length of `d` normal to the direction `t`.
fn normal(d: Point3, t: Point3) -> f64 {
    let l2 = t.dot(t);
    let n2 = if l2 > 0.0 { d.dot(d) - d.dot(t).powi(2) / l2 } else { d.dot(d) };
    n2.max(0.0).sqrt()
}

/// The largest distance between passes `a` and `b` at the same
/// stations (both solid), measured normal to each pass in turn (two
/// translates in theta need not be parallel on a twisted flank), or
/// the ridge read where the ground between asks more (module docs),
/// and the station it stands at.
pub(super) fn gap(f: &Field<'_>, a: &Row, b: &Row) -> (f64, usize) {
    let mut worst = (0.0f64, 0usize);
    for j in 0..a.len().min(b.len()) {
        let (Some(p), Some(q)) = (a[j], b[j]) else { continue };
        let n = normal(q - p, tangent(a, j)).max(normal(q - p, tangent(b, j)));
        let n = ridge_gap(f, a, b, j).map_or(n, |g| n.max(g));
        if n > worst.0 {
            worst = (n, j);
        }
    }
    worst
}

/// The point `a + (b - a) t`.
pub(super) fn lerp(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

/// The point of pass `b` nearest `p`, about grid station `j`: the
/// quadratic through `b`'s centres at stations `j - 1..=j + 1` in the
/// axial station (a straight piece where a neighbour is air, `b[j]`
/// alone where both are), searched over those stations. A twisted
/// pass's nearest point stands well off `p`'s own station, and the
/// pass bends between grid stations by more than the cusp.
pub(super) fn foot(f: &Field<'_>, b: &Row, j: usize, p: Point3) -> Option<Point3> {
    let q = b.get(j).copied().flatten()?;
    let at = |i: Option<usize>| i.and_then(|i| Some((f.grid.get(i).copied()?, b.get(i).copied().flatten()?)));
    let (lo, hi) = (at(j.checked_sub(1)), at(Some(j + 1)));
    let v = f.grid[j];
    let curve = |s: f64| -> Point3 {
        match (lo, hi) {
            (Some((v0, a)), Some((v1, c))) => {
                // Lagrange weights at stations v0 < v < v1.
                let (w0, w1, w2) = (
                    (s - v) * (s - v1) / ((v0 - v) * (v0 - v1)),
                    (s - v0) * (s - v1) / ((v - v0) * (v - v1)),
                    (s - v0) * (s - v) / ((v1 - v0) * (v1 - v)),
                );
                Point3::new(
                    a.x * w0 + q.x * w1 + c.x * w2,
                    a.y * w0 + q.y * w1 + c.y * w2,
                    a.z * w0 + q.z * w1 + c.z * w2,
                )
            }
            (Some((v0, a)), None) => lerp(a, q, (s - v0) / (v - v0)),
            (None, Some((v1, c))) => lerp(q, c, (s - v) / (v1 - v)),
            (None, None) => q,
        }
    };
    let (mut s0, mut s1) = (lo.map_or(v, |x| x.0), hi.map_or(v, |x| x.0));
    if s1 <= s0 {
        return Some(q);
    }
    let far = |s: f64| {
        let d = curve(s) - p;
        d.dot(d)
    };
    // A golden-section search: the distance is unimodal over one
    // station either side at the passes' spacing.
    let g = 0.5 * (5.0f64.sqrt() - 1.0);
    for _ in 0..40 {
        let (a, c) = (s1 - g * (s1 - s0), s0 + g * (s1 - s0));
        if far(a) <= far(c) {
            s1 = c;
        } else {
            s0 = a;
        }
    }
    Some(curve(0.5 * (s0 + s1)))
}

/// The part point nearest `c` among the facets of `c`'s station bin.
pub(super) fn nearest(f: &Field<'_>, c: Point3) -> Option<Point3> {
    let (facets, boxes) = f.near((c - f.ax.origin).dot(f.ax.dir));
    let (mut best, mut at) = (f64::INFINITY, None);
    for (t, b) in facets.iter().zip(boxes) {
        let out = [c.x - b[3], b[0] - c.x, c.y - b[4], b[1] - c.y, c.z - b[5], b[2] - c.z];
        let (ox, oy, oz) = (out[0].max(out[1]).max(0.0), out[2].max(out[3]).max(0.0), out[4].max(out[5]).max(0.0));
        if ox * ox + oy * oy + oz * oz >= best * best {
            continue;
        }
        let s = closest_pt_tri(c, &[t.a, t.b, t.c]);
        let d = (s - c).dot(s - c).sqrt();
        if d < best {
            (best, at) = (d, Some(s));
        }
    }
    at
}

/// The flat-ground centre gap equivalent to the cusp passes `a` and
/// `b` leave on the part about grid station `j` (module docs), read
/// from each pass's centre there to the other pass's nearest point;
/// `None` where the ground between asks no more than flat ground's
/// (flat or convex ground: the centre gap holds the cusp there), or
/// where either pass is air or no part face stands near.
fn ridge_gap(f: &Field<'_>, a: &Row, b: &Row, j: usize) -> Option<f64> {
    let level = f.r + f.margin;
    let mut out: Option<f64> = None;
    for (own, other) in [(a, b), (b, a)] {
        let Some(c) = own[j] else { continue };
        let Some(o) = foot(f, other, j, c) else { continue };
        let co = (o - c).dot(o - c).sqrt();
        let Some(s) = nearest(f, lerp(c, o, 0.5)) else { continue };
        let reach = (s - c).dot(s - c).min((s - o).dot(s - o));
        let g = 2.0 * (reach - level * level).max(0.0).sqrt();
        if g > co + DEEP {
            out = Some(out.map_or(g, |w| w.max(g)));
        }
    }
    out
}
