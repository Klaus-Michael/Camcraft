//! The plan geometry of [`super`] (#8329): two triangles seen from above, the
//! area that they share, and the distance between their planes over it.
//!
//! Provenance: our own code; the overlap is convex clipping (Sutherland and
//! Hodgman, 1974). It serves the document's fixtures only.

use crate::geometry::{Aabb, Triangle};

/// Shared areas under this are an edge or a corner, mm^2.
pub(super) const MIN_AREA: f64 = 1e-6;
/// The narrowest overlap that counts as a contact, mm. The rounding of an
/// STL with 32-bit numbers reaches a few hundredths of a micron at the
/// plate's coordinates, and `MIN_AREA` on a 30 mm side is reached by a
/// overlap of a few hundredths of a nanometre. A sliver of that width is
/// file dust, not a seat (#8329 pre-check C).
const MIN_WIDTH: f64 = 1e-3;

pub(super) type P2 = (f64, f64);

/// Twice the signed area of `t` seen from above: over 0 when it points up.
pub(super) fn plan2(t: &Triangle) -> f64 {
    (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.c.x - t.a.x) * (t.b.y - t.a.y)
}

/// Six times the signed volume of a mesh: under 0 when it is wound inside out.
pub(super) fn volume6(tris: &[Triangle]) -> f64 {
    let o = tris.first().map_or((0.0, 0.0, 0.0), |t| (t.a.x, t.a.y, t.a.z));
    tris.iter()
        .map(|t| {
            let [a, b, c] = [t.a, t.b, t.c].map(|p| (p.x - o.0, p.y - o.1, p.z - o.2));
            a.0 * (b.1 * c.2 - b.2 * c.1) - a.1 * (b.0 * c.2 - b.2 * c.0) + a.2 * (b.0 * c.1 - b.1 * c.0)
        })
        .sum()
}

/// A plan triangle with its corners counter-clockwise.
pub(super) fn ccw(t: &Triangle) -> [P2; 3] {
    let (a, b, c) = ((t.a.x, t.a.y), (t.b.x, t.b.y), (t.c.x, t.c.y));
    if plan2(t) < 0.0 { [a, c, b] } else { [a, b, c] }
}

pub(super) fn rect(b: &Aabb) -> Vec<[P2; 3]> {
    let (p, q, r, s) = ((b.min.x, b.min.y), (b.max.x, b.min.y), (b.max.x, b.max.y), (b.min.x, b.max.y));
    vec![[p, q, r], [p, r, s]]
}

/// The part of `subject` inside the convex counter-clockwise `clip`.
pub(super) fn clip(subject: &[P2], clip: &[P2; 3]) -> Vec<P2> {
    let mut out = subject.to_vec();
    for k in 0..3 {
        let (a, b) = (clip[k], clip[(k + 1) % 3]);
        let side = |p: P2| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let from = std::mem::take(&mut out);
        for (i, &p) in from.iter().enumerate() {
            let q = from[(i + 1) % from.len()];
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
                let f = sp / (sp - sq);
                out.push((p.0 + f * (q.0 - p.0), p.1 + f * (q.1 - p.1)));
            }
        }
    }
    out
}

pub(super) fn area(p: &[P2]) -> f64 {
    let twice: f64 = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    0.5 * twice.abs()
}

/// Is this overlap at least [`MIN_WIDTH`] wide? The narrower side of the
/// region's box is its width: a sliver along one side is no seat. The box
/// turns with the region, so a sliver crossed at an angle reads wide in it;
/// twice the area over the perimeter does not turn, and both must pass
/// (#8329 pre-read).
fn wide_enough(p: &[P2]) -> bool {
    let mut lo = (f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut edge = 0.0;
    for i in 0..p.len() {
        let q = p[i];
        let r = p[(i + 1) % p.len()];
        lo = (lo.0.min(q.0), lo.1.min(q.1));
        hi = (hi.0.max(q.0), hi.1.max(q.1));
        edge += (r.0 - q.0).hypot(r.1 - q.1);
    }
    (hi.0 - lo.0).min(hi.1 - lo.1) > MIN_WIDTH && edge > 0.0 && 2.0 * area(p) / edge > MIN_WIDTH
}

fn boxes_apart(a: &[P2; 3], b: &[P2; 3]) -> bool {
    let lo = |t: &[P2; 3], f: fn(&P2) -> f64| t.iter().map(f).fold(f64::INFINITY, f64::min);
    let hi = |t: &[P2; 3], f: fn(&P2) -> f64| t.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    lo(a, |p| p.0) >= hi(b, |p| p.0) || lo(b, |p| p.0) >= hi(a, |p| p.0) || lo(a, |p| p.1) >= hi(b, |p| p.1) || lo(b, |p| p.1) >= hi(a, |p| p.1)
}

/// Do two boxes lie over each other, seen from above?
pub(super) fn over(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y
}

/// The height of the plane of `t` at a plan point.
fn height(t: &Triangle, p: &P2) -> f64 {
    let turn = plan2(t);
    let v = ((p.0 - t.a.x) * (t.c.y - t.a.y) - (t.c.x - t.a.x) * (p.1 - t.a.y)) / turn;
    let w = ((t.b.x - t.a.x) * (p.1 - t.a.y) - (p.0 - t.a.x) * (t.b.y - t.a.y)) / turn;
    t.a.z + v * (t.b.z - t.a.z) + w * (t.c.z - t.a.z)
}

/// A triangle, its plan and the slope (dz/dx, dz/dy) of its plane.
pub(super) struct Face<'a> {
    tri: &'a Triangle,
    plan: [P2; 3],
    slope: P2,
}

impl<'a> Face<'a> {
    /// `tri` is no wall: its plan area is over [`MIN_AREA`].
    pub(super) fn new(tri: &'a Triangle) -> Self {
        let turn = plan2(tri);
        let (u, v) = (
            (tri.b.x - tri.a.x, tri.b.y - tri.a.y, tri.b.z - tri.a.z),
            (tri.c.x - tri.a.x, tri.c.y - tri.a.y, tri.c.z - tri.a.z),
        );
        let slope = ((u.2 * v.1 - u.1 * v.2) / turn, (u.0 * v.2 - u.2 * v.0) / turn);
        Self { tri, plan: ccw(tri), slope }
    }

    /// The least and the largest height of this face over `low` in the area
    /// that they share; `None` when they share no more than an edge.
    pub(super) fn heights_over(&self, low: &Face) -> Option<(f64, f64)> {
        if boxes_apart(&self.plan, &low.plan) {
            return None;
        }
        let shared = clip(&self.plan, &low.plan);
        if area(&shared) <= MIN_AREA || !wide_enough(&shared) {
            return None;
        }
        let gaps = shared.iter().map(|p| height(self.tri, p) - height(low.tri, p));
        Some(gaps.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), g| (a.min(g), b.max(g))))
    }

    /// How steep the plane is, mm for each mm.
    pub(super) fn steep(&self) -> f64 {
        self.slope.0.hypot(self.slope.1)
    }
}
