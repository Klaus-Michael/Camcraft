//! Tests of the #7492 facet grid (`facet_grid`): the grid's answer is the
//! every-facet answer of `traverse_solids::top_under`, bit for bit, and an
//! ask about one column reads only the facets near it. Our own fixtures.

use super::*;
use crate::geometry::{Point3, cube};

/// A small xorshift: the same numbers on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// A closed height map on a `step` grid over `size` x `size`: a plate 40
/// tall, a pocket to Z 10 in its middle and a groove to Z 4 near one side
/// (the shape of #7492's deep pocket, smaller).
fn pocket(size: f64, step: f64) -> Vec<Triangle> {
    let h = |x: f64, y: f64| {
        let (a, b) = (size / 4.0, 3.0 * size / 4.0);
        if (a..=b).contains(&x) && (a..=b).contains(&y) {
            10.0
        } else if (size - 8.0..=size - 4.0).contains(&x) && (4.0..=size - 4.0).contains(&y) {
            4.0
        } else {
            40.0
        }
    };
    let n = (size / step).round() as usize;
    let p = |i: usize, j: usize, z: Option<f64>| {
        let (x, y) = (i as f64 * step, j as f64 * step);
        Point3::new(x, y, z.unwrap_or_else(|| h(x, y)))
    };
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let (a, b, c, d) = (p(i, j, None), p(i + 1, j, None), p(i + 1, j + 1, None), p(i, j + 1, None));
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
            let (a, b, c, d) = (p(i, j, Some(0.0)), p(i + 1, j, Some(0.0)), p(i + 1, j + 1, Some(0.0)), p(i, j + 1, Some(0.0)));
            f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c)]);
        }
    }
    let mut wall = |top: Vec<Point3>| {
        for k in 0..top.len() - 1 {
            let (t0, t1) = (top[k], top[k + 1]);
            let (b0, b1) = (Point3::new(t0.x, t0.y, 0.0), Point3::new(t1.x, t1.y, 0.0));
            f.extend([Triangle::new(b0, b1, t1), Triangle::new(b0, t1, t0)]);
        }
    };
    wall((0..=n).map(|i| p(i, 0, None)).collect());
    wall((0..=n).map(|j| p(n, j, None)).collect());
    wall((0..=n).rev().map(|i| p(i, n, None)).collect());
    wall((0..=n).rev().map(|j| p(0, j, None)).collect());
    f
}

/// Facets in no order: slivers, upright walls, a few wide ones.
fn soup(rng: &mut Rng, n: usize) -> Vec<Triangle> {
    let mut f = Vec::new();
    for k in 0..n {
        let c = Point3::new(rng.range(-5.0, 35.0), rng.range(-5.0, 35.0), rng.range(-5.0, 45.0));
        let s = if k % 50 == 0 { 30.0 } else { rng.range(0.0, 3.0) };
        let mut v = || Point3::new(c.x + rng.range(-s, s), c.y + rng.range(-s, s), c.z + rng.range(-s, s));
        let (a, b, mut d) = (v(), v(), v());
        if k % 7 == 0 {
            d = Point3::new(a.x, a.y, d.z); // an upright facet: no plan area
        }
        f.push(Triangle::new(a, b, d));
    }
    f
}

/// Both answers, as bits.
fn same(g: &FacetGrid, solids: &[&[Triangle]], q: Point2, r: f64) {
    let bits = |t: Option<f64>| t.map(f64::to_bits);
    let (fast, slow) = (g.top_under(q, r), top_under(solids, q, q, r));
    assert_eq!(bits(fast), bits(slow), "q ({}, {}) r {r}: grid {fast:?}, every facet {slow:?}", q.x, q.y);
}

const RADII: [f64; 8] = [0.0, 1e-6, 0.05, 0.5, 1.0, 3.0, 16.0, 16.05];

#[test]
fn the_grid_reads_the_same_top_as_every_facet_bit_for_bit() {
    let mut rng = Rng(0x7492_5448_1091_2121);
    let (part, stock, odd) = (pocket(16.0, 0.5), cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(19.0, 19.0, 41.0)).facets.to_vec(), soup(&mut rng, 200));
    let solids: [&[Triangle]; 3] = [&stock, &part, &odd];
    let g = FacetGrid::new(&solids);
    assert!(g.nx > 1 && g.ny > 1, "a grid was built");
    let mut asks: Vec<Point2> = Vec::new();
    // Cell borders and corners, and a hair either side of them.
    for k in 0..=g.nx.max(g.ny) {
        let v = g.lo[0] + k as f64 * g.cell;
        for d in [0.0, -1e-9, 1e-9, -MARGIN, MARGIN] {
            asks.push(Point2::new(v + d, rng.range(-5.0, 35.0)));
            asks.push(Point2::new(rng.range(-5.0, 35.0), g.lo[1] + k as f64 * g.cell + d));
            asks.push(Point2::new(v + d, g.lo[1] + k as f64 * g.cell + d));
        }
    }
    // Facet vertices, edge midpoints, and points just off them.
    for t in part.iter().step_by(61).chain(odd.iter().step_by(5)) {
        for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            asks.push(Point2::new(p.x, p.y));
            asks.push(Point2::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0));
            asks.push(Point2::new(p.x + 1e-7, p.y - 1e-7));
        }
    }
    // Anywhere, and off the mesh and the grid.
    for _ in 0..400 {
        asks.push(Point2::new(rng.range(-60.0, 90.0), rng.range(-60.0, 90.0)));
    }
    for q in &asks {
        for r in RADII {
            same(&g, &solids, *q, r);
        }
    }
}

#[test]
fn odd_facets_and_odd_asks_read_as_every_facet_does() {
    let mut rng = Rng(0x0dd_7492);
    let mut odd = soup(&mut rng, 200);
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    odd.extend([
        Triangle::new(p(f64::NAN, 1.0, 50.0), p(2.0, 2.0, 50.0), p(1.0, 3.0, 50.0)),
        Triangle::new(p(1.0, 1.0, f64::NAN), p(2.0, 2.0, 1.0), p(1.0, 3.0, 1.0)),
        Triangle::new(p(1.0, 1.0, 60.0), p(f64::INFINITY, 2.0, 60.0), p(1.0, 3.0, 60.0)),
        Triangle::new(p(1.0, 1.0, f64::INFINITY), p(2.0, 2.0, 1.0), p(1.0, 3.0, 1.0)),
        Triangle::new(p(5.0, 5.0, 70.0), p(2e6, 5.0, 70.0), p(5.0, 6.0, 70.0)), // past FAR
        Triangle::new(p(-1e5, -1e5, -1.0), p(1e5, -1e5, -1.0), p(0.0, 1e5, -1.0)), // a huge one
    ]);
    let part = pocket(12.0, 1.0);
    let empty: Vec<Triangle> = Vec::new();
    let solids: [&[Triangle]; 3] = [&empty, &odd, &part];
    let g = FacetGrid::new(&solids);
    let mut asks = vec![
        Point2::new(f64::NAN, 1.0),
        Point2::new(1.0, f64::INFINITY),
        Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        Point2::new(2e6, 1.0),
        Point2::new(-FAR, FAR),
        Point2::new(1.5, 2.0),
        Point2::new(3.0, 5.5),
    ];
    for _ in 0..500 {
        asks.push(Point2::new(rng.range(-10.0, 40.0), rng.range(-10.0, 40.0)));
    }
    for q in &asks {
        for r in RADII.into_iter().chain([-1.0, f64::NAN, f64::INFINITY, 2e6]) {
            same(&g, &solids, *q, r);
        }
    }
    // No facet at all, and nothing near: no grid, the same answers.
    let none: [&[Triangle]; 1] = [&empty];
    let g = FacetGrid::new(&none);
    assert_eq!(g.nx, 0);
    same(&g, &none, Point2::new(1.0, 1.0), 1.0);
}

/// The work-count pin: a column ask reads a few facets, not the solids.
/// Red when the grid hands back every facet (the linear read of `main`).
#[test]
fn a_column_ask_reads_only_the_facets_near_it() {
    let mut rng = Rng(0x5ca1_7492);
    let (part, stock) = (pocket(40.0, 0.5), cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(43.0, 43.0, 41.0)).facets.to_vec());
    let solids: [&[Triangle]; 2] = [&stock, &part];
    let total = stock.len() + part.len();
    let g = FacetGrid::new(&solids);
    let (mut most, mut sum) = (0usize, 0usize);
    for _ in 0..2000 {
        let q = Point2::new(rng.range(0.0, 40.0), rng.range(0.0, 40.0));
        let read = g.candidates(q, 1e-6).map_or(total, |c| c.len());
        (most, sum) = (most.max(read), sum + read);
        same(&g, &solids, q, 1e-6);
    }
    assert!(total > 25_000, "{total} facets");
    // About 8 here: the stock's top and bottom, which every ask reads, and the part's two faces.
    assert!(most <= 16, "a column ask read {most} of {total} facets");
    assert!(sum / 2000 <= 12, "a column ask read {} facets on average", sum / 2000);
    // A holder's band (r 16) reads the facets under its square, not all.
    let read = g.candidates(Point2::new(20.0, 20.0), 16.0).map_or(total, |c| c.len());
    assert!(read < total * 3 / 4, "a band ask read {read} of {total} facets");
    // The grid's own memory stays near the mesh's size or under it.
    let mesh = total * std::mem::size_of::<Triangle>();
    assert!(g.bytes() <= mesh, "grid {} bytes for a {mesh}-byte mesh", g.bytes());
}
