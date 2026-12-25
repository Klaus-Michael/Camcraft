//! Implements the walls of the distance field (#4895 step b1, design 4.2): the reflex vertices of the clearing region as the bends of the shortest paths, the visibility of a segment by the orientation test (O'Rourke, Computational Geometry in C, 1998, 7.2), the path lengths to the bends over the tangent visibility graph by Dijkstra's algorithm (1959), and g(p) as the least length over the bends that p sees.

use super::{DIST_TOO_MANY, FRONTS_NOT_REACHED, MAX_DIST_WORK};
use crate::verdict::{Refusal, Stage};
use crate::{Point2, Region, in_area, seg_dist};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A root of the shortest path map: S, or a reflex vertex of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Root {
    pub at: Point2,
    /// The two wall neighbours of a vertex; none for S.
    pub nb: Option<[Point2; 2]>,
    /// The length of the shortest path from S.
    pub d: f64,
    pub parent: Option<usize>,
}

/// The walls of the clearing region and the roots, S first.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Walls {
    region: Region,
    edges: Vec<[Point2; 2]>,
    pub roots: Vec<Root>,
    pub children: Vec<Vec<usize>>,
    /// The first and the last visit of each root in a walk of the tree.
    span: Vec<(usize, usize)>,
}

pub(super) fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

pub(super) fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

pub(super) fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The distance (mm) within which a wall point touches a line: a shortest
/// path grazes a vertex on it (a shadow ray, a wall edge), not crosses it.
/// It is far below [`crate::KERNEL_TOL`] and far above the rounding of the
/// products (`docs/decisions/7646-distance-gaps.md`, number 1).
const TOUCH: f64 = 1e-9;

/// True when the points with the cross values `s` and `t` (`len` times their
/// distance from a line) are on the two sides of it, neither one touching.
fn opposite(s: f64, t: f64, len: f64) -> bool {
    let e = TOUCH * len;
    (s > e && t < -e) || (s < -e && t > e)
}

/// True when the line from the root to `x` leaves both wall neighbours of
/// the root on one side: the only way that a shortest path can bend there.
pub(super) fn tangent(r: &Root, x: Point2) -> bool {
    r.nb.is_none_or(|[a, b]| {
        let d = sub(x, r.at);
        !opposite(cross(d, sub(a, r.at)), cross(d, sub(b, r.at)), d.x.hypot(d.y))
    })
}

/// Point in polygon by the parity of the crossings of a ray to +X.
fn in_loop(pts: &[Point2], q: Point2) -> bool {
    let mut inside = false;
    for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}

fn too_many(at: Point2) -> Refusal {
    Refusal::new(Stage::Distance, DIST_TOO_MANY).at(at).fix("split the selection, coarsen its curves or take a larger step")
}

impl Walls {
    /// The walls of `region`, the piece of S checked, and the shortest path
    /// lengths from `at` to each reflex vertex.
    pub(super) fn new(region: &Region, at: Point2) -> Result<Self, Refusal> {
        for l in region.loops().iter().filter(|l| l.is_ccw()) {
            if !in_loop(l.points(), at) {
                let far = l.points().first().copied().unwrap_or(at);
                return Err(Refusal::new(Stage::Distance, FRONTS_NOT_REACHED).at(far).fix("plan each piece of the clearing region from its own entry point"));
            }
        }
        let mut edges = Vec::new();
        let mut roots = vec![Root { at, nb: None, d: 0.0, parent: None }];
        for l in region.loops() {
            let pts = l.points();
            let n = pts.len();
            for k in 0..n {
                let (a, b, c) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                edges.push([b, c]);
                // The region is on the left of each loop: a right turn is reflex.
                if cross(sub(b, a), sub(c, b)) < 0.0 {
                    roots.push(Root { at: b, nb: Some([a, c]), d: f64::INFINITY, parent: None });
                }
            }
        }
        #[allow(clippy::cast_precision_loss)] // counts far below 2^52
        let (n, e) = (roots.len() as f64, edges.len() as f64);
        if n * (n + e) > MAX_DIST_WORK {
            return Err(too_many(at));
        }
        let mut w = Self { region: region.clone(), edges, roots, children: Vec::new(), span: Vec::new() };
        w.paths(at)?;
        Ok(w)
    }

    /// Dijkstra over the tangent visibility graph, with a work count.
    fn paths(&mut self, at: Point2) -> Result<(), Refusal> {
        let n = self.roots.len();
        let mut done = vec![false; n];
        let mut heap = BinaryHeap::from([Reverse((0u64, 0usize))]);
        let mut work = 0.0_f64;
        #[allow(clippy::cast_precision_loss)]
        let per = self.edges.len() as f64;
        while let Some(Reverse((_, u))) = heap.pop() {
            if done[u] {
                continue;
            }
            done[u] = true;
            let ru = self.roots[u];
            // `done` has one entry for each root; root 0 is the entry point.
            for (v, &reached) in done.iter().enumerate().skip(1) {
                let rv = self.roots[v];
                if reached || !tangent(&rv, ru.at) || !tangent(&ru, rv.at) {
                    continue;
                }
                let dv = ru.d + dist(ru.at, rv.at);
                if dv >= rv.d {
                    continue;
                }
                work += per;
                if work > MAX_DIST_WORK {
                    return Err(too_many(at));
                }
                if self.visible(ru.at, rv.at, &[ru.at, rv.at]) {
                    self.roots[v].d = dv;
                    self.roots[v].parent = Some(u);
                    heap.push(Reverse((dv.to_bits(), v)));
                }
            }
        }
        self.drop_unused()?;
        self.tree();
        Ok(())
    }

    /// Drops the reflex vertices that no tangent path reaches: no shortest
    /// path bends at one (the vertex of a round that S sees whole, as the
    /// flattened round of a T corner). A dropped vertex that no kept root
    /// sees is a place that the map does not reach: refused.
    fn drop_unused(&mut self) -> Result<(), Refusal> {
        let (mut at, mut keep, mut lost) = (Vec::with_capacity(self.roots.len()), Vec::new(), Vec::new());
        for r in &self.roots {
            at.push(keep.len());
            if r.d.is_finite() {
                keep.push(*r);
            } else {
                lost.push(*r);
            }
        }
        // A parent is a reached root, so it is kept; its place moves up.
        keep.iter_mut().for_each(|r| r.parent = r.parent.map(|u| at[u]));
        self.roots = keep;
        for l in lost {
            if !(0..self.roots.len()).any(|i| self.sees(i, l.at)) {
                return Err(Refusal::new(Stage::Distance, FRONTS_NOT_REACHED).at(l.at).fix("plan each piece of the clearing region from its own entry point"));
            }
        }
        Ok(())
    }

    /// The children of each root and the spans of an iterative depth-first walk.
    fn tree(&mut self) {
        let n = self.roots.len();
        self.children = vec![Vec::new(); n];
        for (v, r) in self.roots.iter().enumerate() {
            if let Some(u) = r.parent {
                self.children[u].push(v);
            }
        }
        self.span = vec![(0, 0); n];
        let (mut clock, mut stack) = (0usize, vec![(0usize, false)]);
        while let Some((u, out)) = stack.pop() {
            if out {
                self.span[u].1 = clock;
                continue;
            }
            self.span[u].0 = clock;
            clock += 1;
            stack.push((u, true));
            stack.extend(self.children[u].iter().map(|&c| (c, false)));
        }
    }

    /// True when `a` is `b` or a root on the shortest path to `b`.
    pub(super) fn ancestor(&self, a: usize, b: usize) -> bool {
        let (x, y) = (self.span[a], self.span[b]);
        x.0 <= y.0 && y.1 <= x.1
    }

    /// True when no wall edge crosses the segment `a`-`b`. The edges at the
    /// points of `skip` are not read (a root on a wall); a touch is no cross.
    fn visible(&self, a: Point2, b: Point2, skip: &[Point2]) -> bool {
        let (lx, hx, ly, hy) = (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y));
        let same = |p: Point2, q: Point2| p.x == q.x && p.y == q.y;
        !self.edges.iter().any(|&[p, q]| {
            if p.x.max(q.x) < lx || p.x.min(q.x) > hx || p.y.max(q.y) < ly || p.y.min(q.y) > hy {
                return false;
            }
            if skip.iter().any(|s| same(*s, p) || same(*s, q)) {
                return false;
            }
            let d = sub(b, a);
            let e = sub(q, p);
            opposite(cross(d, sub(p, a)), cross(d, sub(q, a)), d.x.hypot(d.y)) && opposite(cross(e, sub(a, p)), cross(e, sub(b, p)), e.x.hypot(e.y))
        })
    }

    /// True when the root `i` sees `x`.
    pub(super) fn sees(&self, i: usize, x: Point2) -> bool {
        let r = &self.roots[i];
        let skip: &[Point2] = if r.nb.is_some() { std::slice::from_ref(&r.at) } else { &[] };
        self.visible(r.at, x, skip)
    }

    pub(super) fn inside(&self, x: Point2) -> bool {
        in_area(&self.region, x)
    }

    /// g(x); none outside the region.
    pub(super) fn g(&self, x: Point2) -> Option<f64> {
        if !(x.x.is_finite() && x.y.is_finite()) || !self.inside(x) {
            return None;
        }
        let mut c: Vec<(f64, usize)> = self.roots.iter().enumerate().filter(|(_, r)| tangent(r, x)).map(|(i, r)| (r.d + dist(r.at, x), i)).collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        c.into_iter().find(|&(_, i)| self.sees(i, x)).map(|(v, _)| v)
    }

    /// The distance from `x` to the nearest wall edge.
    pub(super) fn to_wall(&self, x: Point2) -> f64 {
        self.edges.iter().map(|&[p, q]| seg_dist(x, p, q)).fold(f64::INFINITY, f64::min)
    }

    pub(super) fn edges(&self) -> &[[Point2; 2]] {
        &self.edges
    }

    /// An upper bound of g: the largest root length plus the diagonal of
    /// the box of the walls (each point sees its last bend).
    pub(super) fn reach_bound(&self) -> f64 {
        let (mut lo, mut hi) = (Point2::new(f64::MAX, f64::MAX), Point2::new(f64::MIN, f64::MIN));
        for &[p, _] in &self.edges {
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
        }
        let far = self.roots.iter().map(|r| r.d).fold(0.0, f64::max);
        far + dist(lo, hi)
    }
}
