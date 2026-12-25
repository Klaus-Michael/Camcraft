//! #4895 step b1: the independent check of the law `distance_field`, a
//! second-order fast-marching grid (Sethian, A fast marching level set method
//! for monotonically advancing fronts, PNAS 1996) with the axis and the
//! diagonal stencils (the multistencil scheme of Hassouna and Farag, IEEE
//! PAMI 2007; the second-order upwind terms of Sethian, Level Set Methods
//! and Fast Marching Methods, 1999, 8.3). It shares no code with the exact stage: the grid knows the
//! control only by its two circles.

use camcraft_pathkernel::Point2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A square grid of nodes `x0 + i h`, `y0 + j h`, `i, j < n`.
pub(super) struct Grid {
    pub x0: f64,
    pub y0: f64,
    pub h: f64,
    pub n: usize,
    pub vals: Vec<f64>,
    pub free: Vec<bool>,
}

impl Grid {
    pub fn node(&self, i: usize, j: usize) -> Point2 {
        Point2::new(self.x0 + i as f64 * self.h, self.y0 + j as f64 * self.h)
    }
    /// True when the node and its eight neighbours are free.
    pub fn deep(&self, i: usize, j: usize) -> bool {
        (i > 0 && j > 0 && i + 1 < self.n && j + 1 < self.n) && (i - 1..=i + 1).all(|a| (j - 1..=j + 1).all(|b| self.free[a * self.n + b]))
    }
}

/// The grid distance from `s` over the free nodes. The nodes within
/// `seed_r` of `s` start with their straight distance (the source).
pub(super) fn march(free: impl Fn(Point2) -> bool, s: Point2, x0: f64, y0: f64, h: f64, n: usize, seed_r: f64) -> Grid {
    let mut g = Grid { x0, y0, h, n, vals: vec![f64::INFINITY; n * n], free: vec![false; n * n] };
    for i in 0..n {
        for j in 0..n {
            g.free[i * n + j] = free(g.node(i, j));
        }
    }
    let mut known = vec![false; n * n];
    let mut heap = BinaryHeap::new();
    for i in 0..n {
        for j in 0..n {
            let q = g.node(i, j);
            let d = (q.x - s.x).hypot(q.y - s.y);
            if g.free[i * n + j] && d <= seed_r {
                g.vals[i * n + j] = d;
                known[i * n + j] = true;
            }
        }
    }
    for k in 0..n * n {
        if known[k] {
            push_neighbours(&mut g, &known, &mut heap, k);
        }
    }
    while let Some(Reverse((_, k))) = heap.pop() {
        if known[k] {
            continue;
        }
        known[k] = true;
        push_neighbours(&mut g, &known, &mut heap, k);
    }
    g
}

fn push_neighbours(g: &mut Grid, known: &[bool], heap: &mut BinaryHeap<Reverse<(u64, usize)>>, k: usize) {
    let (i, j, n) = (k / g.n, k % g.n, g.n);
    let (im, jm) = (i.wrapping_sub(1), j.wrapping_sub(1));
    let near = [(im, j), (i + 1, j), (i, jm), (i, j + 1), (im, jm), (im, j + 1), (i + 1, jm), (i + 1, j + 1)];
    for (a, b) in near {
        if a >= n || b >= n || known[a * n + b] || !g.free[a * n + b] {
            continue;
        }
        let v = solve(g, known, a, b);
        if v < g.vals[a * n + b] {
            g.vals[a * n + b] = v;
            heap.push(Reverse((v.to_bits(), a * n + b)));
        }
    }
}

/// The upwind update of the eikonal equation |grad u| = 1 at one node: the
/// least of the axis stencil (spacing h) and the diagonal stencil (h sqrt 2),
/// each with the second-order term where two known nodes lie upwind.
fn solve(g: &Grid, known: &[bool], i: usize, j: usize) -> f64 {
    let n = g.n;
    let at = |di: isize, dj: isize| {
        let (a, b) = (i.wrapping_add_signed(di), j.wrapping_add_signed(dj));
        if a < n && b < n && known[a * n + b] { g.vals[a * n + b] } else { f64::INFINITY }
    };
    let term = |di: isize, dj: isize, h: f64| -> Option<(f64, f64)> {
        let (fwd, back) = (at(di, dj), at(-di, -dj));
        let (s, u1) = if fwd <= back { (1, fwd) } else { (-1, back) };
        if !u1.is_finite() {
            return None;
        }
        let u2 = at(2 * s * di, 2 * s * dj);
        Some(if u2 <= u1 { (2.25 / (h * h), (4.0 * u1 - u2) / 3.0) } else { (1.0 / (h * h), u1) })
    };
    let d = g.h * std::f64::consts::SQRT_2;
    let axis = quad(&[term(1, 0, g.h), term(0, 1, g.h)]);
    let diag = quad(&[term(1, 1, d), term(1, -1, d)]);
    axis.min(diag)
}

/// The root of `sum a (u - b)^2 = 1` over the terms, upwind of each `b`;
/// with one term when two give no upwind root.
fn quad(terms: &[Option<(f64, f64)>]) -> f64 {
    let mut t: Vec<(f64, f64)> = terms.iter().flatten().copied().collect();
    t.sort_by(|x, y| x.1.total_cmp(&y.1));
    while let Some(&(a0, b0)) = t.first() {
        let (a, bb, c) = t.iter().fold((0.0, 0.0, -1.0), |(a, bb, c), &(al, b)| (a + al, bb - 2.0 * al * b, c + al * b * b));
        let disc = bb * bb - 4.0 * a * c;
        if disc >= 0.0 {
            let u = (-bb + disc.sqrt()) / (2.0 * a);
            if t.iter().all(|&(_, b)| u >= b) {
                return u;
            }
        }
        if t.len() == 1 {
            return b0 + 1.0 / a0.sqrt();
        }
        t.pop();
    }
    f64::INFINITY
}
