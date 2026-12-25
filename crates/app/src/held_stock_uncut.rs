//! The faces and the heights of an uncut stock (#8305), from its own surface: a
//! box, or a closed mesh. Exact at any angle of a frame, and no column is read.
//! Provenance: a facet clipped to a strip is the plain Sutherland-Hodgman
//! method (1974).

use super::{Foot, Plan, Range, TOL, Uncut};
use crate::geometry::{Point3, Triangle};

/// A point in a frame: along it, across it, and its Z.
type At = [f64; 3];

const NONE: Range = (f64::INFINITY, f64::NEG_INFINITY);

/// The surface as facets in the frame of `plan`.
fn facets(w: &Uncut, plan: &Plan, mut visit: impl FnMut([At; 3])) {
    let at = |p: Point3| {
        let (a, c) = plan.local(p.x, p.y);
        [a, c, p.z]
    };
    let mut each = |t: &Triangle| visit([at(t.a), at(t.b), at(t.c)]);
    match w {
        Uncut::Mesh(all) => all.iter().for_each(each),
        Uncut::Box(b) => {
            let p = |i: usize| {
                Point3::new(
                    if i & 1 == 0 { b.min.x } else { b.max.x },
                    if i & 2 == 0 { b.min.y } else { b.max.y },
                    if i & 4 == 0 { b.min.z } else { b.max.z },
                )
            };
            for [a, b, c, d] in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
                each(&Triangle::new(p(a), p(b), p(c)));
                each(&Triangle::new(p(a), p(c), p(d)));
            }
        }
    }
}

/// `r`, without a touch at its ends.
fn inside(r: Range) -> Range {
    if r.1 - r.0 > 4.0 * TOL { (r.0 + TOL, r.1 - TOL) } else { r }
}

/// How far the surface reaches in number `of`, where the others are within
/// their ranges.
fn reach(w: &Uncut, plan: &Plan, within: [(usize, Range); 2], of: usize) -> Option<Range> {
    let mut out = NONE;
    facets(w, plan, |t| {
        let span = |k: usize| t.iter().fold(NONE, |o, p| (o.0.min(p[k]), o.1.max(p[k])));
        let mine = span(of);
        // Not further than what is known, or beside the ranges: nothing to clip.
        if mine.0 >= out.0 && mine.1 <= out.1 {
            return;
        }
        let spans = within.map(|(k, r)| (span(k), r));
        if spans.iter().any(|(s, r)| s.0 > r.1 || s.1 < r.0) {
            return;
        }
        if spans.iter().all(|(s, r)| s.0 >= r.0 && s.1 <= r.1) {
            out = (out.0.min(mine.0), out.1.max(mine.1));
            return;
        }
        let mut poly = t.to_vec();
        for (k, r) in within {
            for (at, side) in [(r.0, 1.0), (r.1, -1.0)] {
                if at.is_finite() {
                    poly = clip(&poly, k, at, side);
                }
            }
        }
        for p in &poly {
            out = (out.0.min(p[of]), out.1.max(p[of]));
        }
    });
    (out.0 <= out.1).then_some(out)
}

/// What of `poly` has `side * (number k - at) >= 0`.
fn clip(poly: &[At], k: usize, at: f64, side: f64) -> Vec<At> {
    let depth = |p: &At| side * (p[k] - at);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (dp, dq) = (depth(p), depth(q));
        if dp >= 0.0 {
            out.push(*p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            let s = dp / (dp - dq);
            out.push([0, 1, 2].map(|i| p[i] + s * (q[i] - p[i])));
        }
    }
    out
}

/// The outermost faces across `plan` at the heights `z`, within `along`.
pub(super) fn faces(w: &Uncut, plan: &Plan, z: Range, along: Range) -> Option<Range> {
    reach(w, plan, [(2, inside(z)), (0, inside(along))], 1)
}

/// The lowest and the highest Z over a footprint.
pub(super) fn heights(w: &Uncut, plan: &Plan, foot: Foot) -> Option<Range> {
    reach(w, plan, [(0, inside(foot.0)), (1, inside(foot.1))], 2)
}
