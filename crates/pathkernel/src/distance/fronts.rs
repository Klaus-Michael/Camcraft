//! Implements the fronts of the distance field (#4895 step b1, design 4.2): for each front g = rho and each root of the shortest path map, the arc of radius rho - d(root) about the root, cut at the walls, at the shadow rays of the tree and at the circles of the other roots (the cut locus), and kept where the root gives the least path (Mitchell, Shortest paths among obstacles in the plane, 1996: the map regions; the circle intersections of Bourke, Intersection of two circles, 1997).

use super::walls::{Walls, cross, dist, sub, tangent};
use super::{About, DIST_TOO_MANY, DistInput, Front, MAX_DIST_WORK, Piece, branches};
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, Point2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Two cut angles closer than this (rad) are one cut.
const SAME_ANGLE: f64 = 1e-12;
/// The share of rho by which a rival must be shorter to win a point. It covers
/// the rounding of the two lengths only: an arc runs past a cut by up to
/// eps / sin(angle of the two arcs), which must stay below the join tolerance.
const REL_EPS: f64 = 1e-12;

/// Each front from the first, step by step, up to the largest g.
pub(super) fn all(w: &Walls, input: &DistInput) -> Result<Vec<Front>, Refusal> {
    #[allow(clippy::cast_precision_loss)] // counts far below 2^52
    let (n, e) = (w.roots.len() as f64, w.edges().len() as f64);
    let count = ((w.reach_bound() - input.first) / input.step).floor().max(0.0) + 1.0;
    if count * n * (n + e) > MAX_DIST_WORK {
        return Err(Refusal::new(Stage::Distance, DIST_TOO_MANY).at(w.roots[0].at).fix("split the selection, coarsen its curves or take a larger step"));
    }
    let mut out = Vec::new();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // count is at most MAX_DIST_WORK
    for k in 0..count as usize {
        #[allow(clippy::cast_precision_loss)]
        let rho = input.first + k as f64 * input.step;
        let pieces = front(w, rho);
        if pieces.is_empty() {
            break;
        }
        out.push(Front { rho, branches: branches::chain(w, &pieces, input.tol)? });
    }
    Ok(out)
}

/// The pieces of the front g = rho, in no order.
fn front(w: &Walls, rho: f64) -> Vec<Piece> {
    let mut out = Vec::new();
    for i in 0..w.roots.len() {
        let r = w.roots[i];
        let rad = rho - r.d;
        if rad <= KERNEL_TOL {
            continue;
        }
        for (lo, hi) in sectors(w, i) {
            arcs(w, i, rad, rho, lo, hi, &mut out);
        }
    }
    out
}

fn angle(v: Point2) -> f64 {
    v.y.atan2(v.x).rem_euclid(TAU)
}

/// The angle ranges about the root where a path can leave it: the whole
/// turn about S; the two tangent sectors about a vertex.
fn sectors(w: &Walls, i: usize) -> Vec<(f64, f64)> {
    let r = w.roots[i];
    let Some([a, b]) = r.nb else { return vec![(0.0, TAU)] };
    let (al, be) = (angle(sub(a, r.at)), angle(sub(b, r.at)));
    let mut cuts = [al, (al + PI).rem_euclid(TAU), be, (be + PI).rem_euclid(TAU)];
    cuts.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    for k in 0..4 {
        let (lo, mut hi) = (cuts[k], cuts[(k + 1) % 4]);
        if k == 3 {
            hi += TAU;
        }
        let m = 0.5 * (lo + hi);
        if hi - lo > SAME_ANGLE && tangent(&r, Point2::new(r.at.x + m.cos(), r.at.y + m.sin())) {
            out.push((lo, hi));
        }
    }
    out
}

/// The box of the arc `lo..hi` about `c`.
fn arc_box(c: Point2, rad: f64, lo: f64, hi: f64) -> [f64; 4] {
    let at = |a: f64| Point2::new(c.x + rad * a.cos(), c.y + rad * a.sin());
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: Point2| b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
    add(at(lo));
    add(at(hi));
    for q in 0..=8 {
        let a = f64::from(q) * FRAC_PI_2;
        if a > lo && a < hi {
            add(at(a));
        }
    }
    b
}

/// The least and the largest distance from `p` to the box `b`.
fn box_range(p: Point2, b: [f64; 4]) -> (f64, f64) {
    let dx = (b[0] - p.x).max(p.x - b[2]).max(0.0);
    let dy = (b[1] - p.y).max(p.y - b[3]).max(0.0);
    let fx = (p.x - b[0]).abs().max((p.x - b[2]).abs());
    let fy = (p.y - b[1]).abs().max((p.y - b[3]).abs());
    (dx.hypot(dy), fx.hypot(fy))
}

/// The points where the segment `p`-`q` meets the circle `c`, `rad`.
fn on_segment(p: Point2, q: Point2, c: Point2, rad: f64) -> Vec<Point2> {
    let (d, f) = (sub(q, p), sub(p, c));
    let a = d.x * d.x + d.y * d.y;
    let b = 2.0 * (f.x * d.x + f.y * d.y);
    let disc = b * b - 4.0 * a * (f.x * f.x + f.y * f.y - rad * rad);
    if a <= 0.0 || disc < 0.0 {
        return Vec::new();
    }
    let s = disc.sqrt();
    [(-b - s) / (2.0 * a), (-b + s) / (2.0 * a)].into_iter().filter(|t| (0.0..=1.0).contains(t)).map(|t| Point2::new(p.x + t * d.x, p.y + t * d.y)).collect()
}

/// The points where two circles meet.
fn on_circle(c0: Point2, r0: f64, c1: Point2, r1: f64) -> Vec<Point2> {
    let d = dist(c0, c1);
    if d <= 0.0 || d > r0 + r1 || d < (r0 - r1).abs() {
        return Vec::new();
    }
    let a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
    let h = (r0 * r0 - a * a).max(0.0).sqrt();
    let u = Point2::new((c1.x - c0.x) / d, (c1.y - c0.y) / d);
    let m = Point2::new(c0.x + a * u.x, c0.y + a * u.y);
    vec![Point2::new(m.x - h * u.y, m.y + h * u.x), Point2::new(m.x + h * u.y, m.y - h * u.x)]
}

/// False when the path parent - root - `m` turns away from the wall at the
/// root: a shorter path cuts that corner, so no point there has g = rho by
/// this root. The test is exact. A length test cannot see it next to the
/// shadow ray of the parent: the gain is of the second order in the angle
/// (`docs/decisions/7753-distance-geometry.md`). True about S.
fn wraps(w: &Walls, i: usize, m: Point2) -> bool {
    let r = &w.roots[i];
    let (Some(pa), Some([a, b])) = (r.parent, r.nb) else { return true };
    let u = sub(r.at, w.roots[pa].at);
    // Both neighbours are on one side of the line of the parent: the wall side.
    let side = cross(u, sub(a, r.at)) + cross(u, sub(b, r.at));
    side * cross(u, sub(m, r.at)) >= 0.0
}

/// The kept pieces of the arc of root `i` in the sector `lo..hi`.
fn arcs(w: &Walls, i: usize, rad: f64, rho: f64, lo: f64, hi: f64, out: &mut Vec<Piece>) {
    let r = w.roots[i];
    let c = r.at;
    let bb = arc_box(c, rad, lo, hi);
    let mut cuts = vec![lo, hi];
    let mut add = |p: Point2| {
        let rel = (angle(sub(p, c)) - lo).rem_euclid(TAU);
        if rel > 0.0 && lo + rel < hi {
            cuts.push(lo + rel);
        }
    };
    for &[p, q] in w.edges() {
        if p.x.max(q.x) >= bb[0] && p.x.min(q.x) <= bb[2] && p.y.max(q.y) >= bb[1] && p.y.min(q.y) <= bb[3] {
            on_segment(p, q, c, rad).into_iter().for_each(&mut add);
        }
    }
    let mut rivals = Vec::new();
    for (j, o) in w.roots.iter().enumerate() {
        let ro = rho - o.d;
        if j == i || ro <= 0.0 || w.ancestor(i, j) {
            continue;
        }
        let (near, far) = box_range(o.at, bb);
        if near < ro {
            rivals.push(j);
            if ro <= far && !w.ancestor(j, i) {
                on_circle(c, rad, o.at, ro).into_iter().for_each(&mut add);
            }
        }
    }
    for &j in &w.children[i] {
        if dist(w.roots[j].at, c) < rad {
            add(w.roots[j].at);
        }
    }
    if let Some(pa) = r.parent {
        let u = sub(c, w.roots[pa].at);
        add(Point2::new(c.x + u.x, c.y + u.y));
    }
    cuts.sort_by(f64::total_cmp);
    let eps = REL_EPS * rho.max(1.0);
    let about = if r.nb.is_some() { About::Vertex } else { About::Seed };
    let mut open: Option<(f64, f64)> = None;
    for win in cuts.windows(2) {
        let (a, b) = (win[0], win[1]);
        if b - a <= SAME_ANGLE {
            if let Some(o) = open.as_mut() {
                o.1 = b;
            }
            continue;
        }
        let mid = 0.5 * (a + b);
        let m = Point2::new(c.x + rad * mid.cos(), c.y + rad * mid.sin());
        let keep = wraps(w, i, m)
            && w.sees(i, m)
            && !rivals.iter().any(|&j| {
                let o = &w.roots[j];
                o.d + dist(o.at, m) < rho - eps && tangent(o, m) && w.sees(j, m)
            })
            && w.inside(m);
        match (keep, open.as_mut()) {
            (true, Some(o)) => o.1 = b,
            (true, None) => open = Some((a, b)),
            (false, Some(_)) => out.extend(open.take().map(|(s, e)| Piece { centre: c, radius: rad, start: s, sweep: e - s, about })),
            (false, None) => {}
        }
    }
    out.extend(open.map(|(s, e)| Piece { centre: c, radius: rad, start: s, sweep: e - s, about }));
}
