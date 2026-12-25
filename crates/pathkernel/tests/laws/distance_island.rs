//! #7753, law `distance_island`: entry points of a pocket with a round island
//! that the stage refused (a vertex arc ran past the shadow ray of its
//! parent). Each gives its fronts, and the values are true. The check shares
//! no code with the stage: the closed form of a shortest path around one
//! circle (the outer wall is convex, so the island is the only obstacle), and
//! the fast-marching grid of `distance_grid.rs`.

use super::boundary_field::{STEP, TOL, circle, p, pocket, poly};
use super::distance_field::run;
use super::distance_grid::march;
use camcraft_pathkernel::distance::DistanceField;
use camcraft_pathkernel::{KernelRegion, Point2};
use std::f64::consts::TAU;

/// The first front and the tool radius 4 plus the leave 0.2.
const FIRST: f64 = 4.0;
const INSET: f64 = 4.2;

/// A pocket with one round island: the island circle, and the test of the
/// clearing region, both as true curves.
struct Case {
    region: KernelRegion,
    island: Point2,
    radius: f64,
    free: fn(Point2) -> bool,
    half: (f64, f64),
}

fn round() -> Case {
    Case {
        region: pocket(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)]),
        island: p(0.0, 5.0),
        radius: 15.0 + INSET,
        free: |q| q.x.hypot(q.y) <= 45.8 && q.x.hypot(q.y - 5.0) >= 19.2,
        half: (45.8, 45.8),
    }
}

fn rect() -> Case {
    Case {
        region: pocket(poly(&[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)]), vec![circle(p(0.0, 8.0), 10.0)]),
        island: p(0.0, 8.0),
        radius: 10.0 + INSET,
        free: |q| q.x.abs() <= 45.8 && q.y.abs() <= 35.8 && q.x.hypot(q.y - 8.0) >= 14.2,
        half: (45.8, 35.8),
    }
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The shortest path from `s` to `q` around the island circle.
fn closed(c: &Case, s: Point2, q: Point2) -> f64 {
    let (o, r) = (c.island, c.radius);
    // A wall point of the flattened island lies up to its flattening inside the circle.
    let (d, e) = (dist(s, o), dist(q, o).max(r));
    let (a1, a2) = ((r / d).acos(), (r / e).acos());
    let turn = ((q.y - o.y).atan2(q.x - o.x) - (s.y - o.y).atan2(s.x - o.x)).rem_euclid(TAU);
    let phi = turn.min(TAU - turn);
    if phi <= a1 + a2 {
        return dist(s, q);
    }
    (d * d - r * r).sqrt() + r * (phi - a1 - a2) + (e * e - r * r).sqrt()
}

/// Each front piece lies on g = rho by the closed form, g is the closed form at
/// the grid nodes next to the fronts, and the grid agrees.
fn check(c: &Case, s: Point2) {
    let f: DistanceField = run(&c.region, s, STEP, FIRST);
    assert!(f.fronts().len() > 30, "S={s:?}: {} fronts", f.fronts().len());
    let h = 0.1;
    let n = (2.0 * c.half.0 / h).round() as usize + 1;
    let grid = march(c.free, s, -c.half.0, -c.half.0, h, n, 1.0);
    let (mut count, mut gridded, mut worst, mut off) = (0, 0, 0.0_f64, 0.0_f64);
    for front in f.fronts() {
        for piece in front.branches().iter().flat_map(|b| b.pieces()) {
            for i in 0..=4 {
                let q = piece.point(f64::from(i) / 4.0);
                worst = worst.max((closed(c, s, q) - front.rho()).abs());
                count += 1;
                // The nearest grid node inside the region, away from the walls.
                let (a, b) = (((q.x + c.half.0) / h).round() as usize, ((q.y + c.half.0) / h).round() as usize);
                if a < n && b < n && grid.deep(a, b) {
                    let node = grid.node(a, b);
                    let g = f.g(node).unwrap_or_else(|| panic!("no g at {node:?}"));
                    off = off.max((grid.vals[a * n + b] - g).abs());
                    worst = worst.max((closed(c, s, node) - g).abs());
                    gridded += 1;
                }
            }
        }
    }
    assert!(count > 3000 && gridded > 3000, "S={s:?}: {count} points, {gridded} on the grid");
    assert!(worst <= TOL, "S={s:?}: a front point or g is {worst} off the closed form");
    // The grid's own error in the shadow of the island: it is first order in
    // h there (0.36 at 0.1, 0.17 at 0.05). The closed form is the exact check.
    assert!(off <= 0.4, "S={s:?}: the grid and the field differ by {off}");
}

#[test]
fn distance_island_round_pocket_gives_true_fronts_from_the_refused_entry_points() {
    let c = round();
    for s in [p(-28.565, 6.9232), p(-21.013390, 14.183833)] {
        check(&c, s);
    }
}

#[test]
fn distance_island_rectangle_gives_true_fronts_from_the_refused_entry_points() {
    let c = rect();
    for s in [p(-36.7361, 4.5045), p(-17.965756, -32.330107)] {
        check(&c, s);
    }
}

/// Two islands: a second entry point. The arc of one island ran past its cut
/// with the arc of the other, by less than the rival margin. No closed form
/// here: the grid alone checks the front points.
#[test]
fn distance_island_two_islands_meet_on_their_cut_locus() {
    let holes = vec![circle(p(-15.0, 8.0), 8.0), circle(p(18.0, -6.0), 7.0)];
    let r = pocket(poly(&[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)]), holes);
    let free = |q: Point2| q.x.abs() <= 45.8 && q.y.abs() <= 35.8 && (q.x + 15.0).hypot(q.y - 8.0) >= 12.2 && (q.x - 18.0).hypot(q.y + 6.0) >= 11.2;
    let s = p(-27.978_224, 19.868_129);
    let f = run(&r, s, STEP, FIRST);
    let (h, half) = (0.1_f64, 45.8_f64);
    let n = (2.0 * half / h).round() as usize + 1;
    let grid = march(free, s, -half, -half, h, n, 1.0);
    let (mut count, mut off) = (0, 0.0_f64);
    for front in f.fronts() {
        for piece in front.branches().iter().flat_map(|b| b.pieces()) {
            for i in 0..=4 {
                let q = piece.point(f64::from(i) / 4.0);
                let (a, b) = (((q.x + half) / h).round() as usize, ((q.y + half) / h).round() as usize);
                if a < n && b < n && grid.deep(a, b) {
                    off = off.max((grid.vals[a * n + b] - f.g(grid.node(a, b)).unwrap_or(f64::INFINITY)).abs());
                    count += 1;
                }
            }
        }
    }
    assert!(count > 3000, "{count} nodes");
    assert!(off <= 0.4, "the grid and the field differ by {off}");
}
