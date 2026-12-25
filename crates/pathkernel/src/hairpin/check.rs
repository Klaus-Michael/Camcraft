//! The checks of a stroke (#4895 step b3, design 4.3 invariants): each point of a move is inside the clearing region (exact: the arc against each edge and vertex, no sample), and has g at most the value of its front plus the tolerance (at the middle of each cell).
use super::{Arc2, Move};
use crate::distance::DistanceField;
use crate::{Point2, Region, in_area, to_loops};
use std::f64::consts::TAU;

/// The spacing (mm) of the checks of g. The law samples the same moves at 0.05 mm against the closed form; the region is checked exactly, not at this spacing.
pub(super) const CHECK_STEP: f64 = 0.5;

/// A point this near (mm) to a wall is on the wall.
const WALL_TOUCH: f64 = 1.0e-5;

/// What a check found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Found {
    Leaves(Point2),
    Ahead(Point2),
}

/// The share (0 to 1, exclusive) of `a` at which it meets the edge `p0`-`p1` of the region: where the circle of `a` crosses or touches the edge and the point is on the arc. Appended to `out`.
fn meets(a: &Arc2, p0: Point2, p1: Point2, out: &mut Vec<f64>) {
    let (c, r) = (a.centre(), a.radius());
    let (dx, dy, fx, fy) = (p1.x - p0.x, p1.y - p0.y, p0.x - c.x, p0.y - c.y);
    let (qa, qb, qc) = (dx * dx + dy * dy, fx * dx + fy * dy, fx * fx + fy * fy - r * r);
    let disc = qb * qb - qa * qc;
    if qa <= 0.0 || disc < 0.0 || !disc.is_finite() {
        return;
    }
    let sq = disc.sqrt();
    for t in [(-qb - sq) / qa, (-qb + sq) / qa] {
        // A margin: a crossing at a vertex can round to 1 + 1e-16 on one edge and -1e-16 on the next (a cut too many does no harm).
        if !(-1.0e-9..=1.0 + 1.0e-9).contains(&t) {
            continue;
        }
        let ang = (p0.y + t * dy - c.y).atan2(p0.x + t * dx - c.x);
        let delta = if a.sweep() >= 0.0 { (ang - a.start()).rem_euclid(TAU) } else { (a.start() - ang).rem_euclid(TAU) };
        let u = delta / a.sweep().abs();
        if u > 0.0 && u < 1.0 {
            out.push(u);
        }
    }
}

/// The first point of `a` outside the region, exactly: the arc is cut at each point where it meets an edge or a vertex of the region (the circle against each edge), and the middle of each part between two such points is tested; a part has no edge in it, so it is wholly inside or wholly outside. A part that is not at all outside by more than [`crate::KERNEL_TOL`] is inside.
fn leaves(area: &Region, a: &Arc2) -> Option<Point2> {
    let mut cuts = vec![0.0, 1.0];
    for l in area.loops() {
        let pts = l.points();
        for (p0, p1) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            meets(a, *p0, *p1, &mut cuts);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2).filter(|w| w[1] - w[0] > 1.0e-12).map(|w| a.point((w[0] + w[1]) / 2.0)).find(|q| !in_area(area, *q))
}

/// The number of cells of an arc: each at most [`CHECK_STEP`] long.
fn cells(a: &Arc2) -> usize {
    ((a.len() / CHECK_STEP).ceil() as usize).clamp(1, 1_000_000)
}

/// The first point of `a` outside the region (exact), or with g above `bound + tol` (or no g). g is checked at the middle of each cell: the field has no stable g on a shadow ray, where two pieces of a front join (a path that grazes a wall vertex), and a front piece ends there.
pub(super) fn arc(area: &Region, field: &DistanceField, a: &Arc2, bound: f64, tol: f64) -> Option<Found> {
    for q in [a.point(0.0), a.point(1.0)] {
        if !in_area(area, q) {
            return Some(Found::Leaves(q));
        }
    }
    if let Some(q) = leaves(area, a) {
        return Some(Found::Leaves(q));
    }
    let n = cells(a);
    for i in 0..n {
        let q = a.point((i as f64 + 0.5) / n as f64);
        match field.g(q) {
            Some(g) if g <= bound + tol => {}
            // The field has no g on a wall edge itself (no root sees a point of the wall it touches).
            None if to_loops(q, area.loops()) <= WALL_TOUCH => {}
            _ => return Some(Found::Ahead(q)),
        }
    }
    None
}

/// The first finding over the moves except the cuts (the front is checked whole before the fit); the biarc is held to `next` (the front it joins), the others to `rho`.
pub(super) fn moves(area: &Region, field: &DistanceField, ms: &[Move], rho: f64, next: f64, tol: f64) -> Option<Found> {
    ms.iter()
        .filter(|m| m.kind() != super::MoveKind::Cut)
        .find_map(|m| arc(area, field, m.arc(), if m.kind() == super::MoveKind::Biarc { next } else { rho }, tol))
}

#[cfg(test)]
mod tests {
    //! #7938: an arc that goes into an island exactly at a vertex. The crossing rounds to t = 1 + 2e-16 on the edge before the vertex and to t = -1e-16 on the edge after it, so a range of exactly 0 to 1 loses it on both edges. The part before the vertex and the part in the island are then one part, and its middle is in the clear.
    use super::*;
    use crate::Loop;

    /// A square 0 to 40 with a square island 16 to 24.
    fn area() -> Region {
        let square = |a: f64, b: f64| Loop::new(vec![Point2::new(a, a), Point2::new(b, a), Point2::new(b, b), Point2::new(a, b)]).unwrap();
        Region::new(vec![square(0.0, 40.0), square(16.0, 24.0)]).unwrap()
    }

    /// The arcs: the centre, the radius, the start and the sweep in degrees, the vertex, and a point of the arc in the island (degrees).
    fn arcs() -> [(Arc2, Point2, f64); 2] {
        let a = |cx: f64, cy: f64, r: f64, start: f64, sweep: f64| Arc2::new(Point2::new(cx, cy), r, start.to_radians(), sweep.to_radians());
        [
            // Into the left edge by 0.97 mm.
            (a(11.2, 19.2, 5.768882040742383, -125.0, 190.0), Point2::new(16.0, 16.0), 0.0),
            // Across the island, 5.3 mm above its lower edge.
            (a(16.8, 13.8, 7.528612089887484, -100.0, 236.0), Point2::new(24.0, 16.0), 60.0),
        ]
    }

    #[test]
    fn an_arc_into_an_island_at_a_vertex_leaves_the_region() {
        let area = area();
        for (a, v, deg) in arcs() {
            assert!(area.loops().iter().any(|l| l.points().contains(&v)), "the region keeps the vertex {v:?}");
            assert!(in_area(&area, a.point(0.0)) && in_area(&area, a.point(1.0)), "the two ends are in the clear");
            let inside = a.point((deg.to_radians() - a.start()) / a.sweep());
            assert!(!in_area(&area, inside), "the arc goes through the island at {inside:?}");
            for run in [a, a.reversed()] {
                let q = leaves(&area, &run).unwrap_or_else(|| panic!("the arc through {v:?} is not found outside"));
                assert!(!in_area(&area, q));
            }
        }
    }

    #[test]
    fn the_crossing_at_a_vertex_is_kept_on_both_edges() {
        let area = area();
        for (a, v, _) in arcs() {
            let at_v = |u: &f64| (a.point(*u).x - v.x).hypot(a.point(*u).y - v.y) < 1.0e-9;
            let mut edges = 0;
            for l in area.loops() {
                let pts = l.points();
                for (p0, p1) in pts.iter().zip(pts.iter().cycle().skip(1)).filter(|(p0, p1)| **p0 == v || **p1 == v) {
                    let mut out = Vec::new();
                    meets(&a, *p0, *p1, &mut out);
                    assert_eq!(out.iter().filter(|u| at_v(u)).count(), 1, "the edge {p0:?} to {p1:?} keeps the crossing at {v:?}: {out:?}");
                    edges += 1;
                }
            }
            assert_eq!(edges, 2, "two edges meet at {v:?}");
        }
    }
}
