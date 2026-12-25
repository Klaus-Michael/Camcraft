//! The gouge oracle of the flat and bull-nose Rotary Flow suite (#7523
//! slice 2): how deep any point of the part lies under the skin of the
//! REAL cutter over a program, read with none of the kernel's code.
//!
//! The cutter is two convex bodies of revolution about its axis: the
//! flute (radius `R`, a corner of radius `c`, its bottom at the tip,
//! open upward) and, when it is wider, the shank (radius `Rs`, a flat
//! bottom at the flute length). The signed depth of a point under a
//! convex body's skin (positive inside) is concave, so over a facet it
//! is bounded from above by the facet's highest point along the axis
//! (the bottom is a supporting plane), by the radius less the facet's
//! nearest lateral distance (the side is a supporting cylinder), and by
//! any corner's depth plus the facet's longest edge (it is 1-Lipschitz).
//! A facet whose bound is under the deepest reading so far, or under
//! `FLOOR`, is left; any other is split in four until its edges are
//! under `EDGE`. The reading is the deepest point read, so a depth over
//! `FLOOR` is read short by at most `EDGE` at a sample, plus the
//! furthest a cutter point moves between two samples; a reading under
//! `FLOOR` says only that the depth is under it.
//!
//! A move is read under the pose the controller holds (the tip straight,
//! the two poses blended linearly and normalised - the suite's own law,
//! `fixture::no_swept_gouge`), from the pose the move before it ended
//! under.
//!
//! Provenance: elementary geometry (the distance to a rounded cylinder,
//! the concavity of a convex body's signed depth); our own fixture code.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use rayon::prelude::*;

/// The finest facet edge the bound splits to, mm.
const EDGE: f64 = 2e-4;
/// Depths under this are not read further, mm: the oracle measures
/// gouges, not clearances.
const AIR: f64 = -0.05;
/// How far off the skin a cut that rests on the part may stand, mm: the
/// ball program's own push-out stands its tips 0.01 mm off the mesh,
/// and the seat only ever moves a point out.
pub const STANDOFF: f64 = 0.011;
/// A facet whose bound is under this depth is not split, mm: half the
/// seat's proved depth, so a cut past the proof is read to `EDGE` and a
/// face the cutter rests on costs no split down to the micron.
pub const FLOOR: f64 = 1e-3;
/// A facet whose bound stands no more than this over the deepest reading
/// is not split, mm: float dust on a face that lies on the cutter's.
const DUST: f64 = 1e-7;

/// The cutter the oracle reads.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub r: f64,
    pub corner: f64,
    pub shank_r: f64,
    pub flute: f64,
}

/// The deepest reading of a program: over its cutting moves, over its
/// rapids, and the move of the deepest cut.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub cut: f64,
    pub rapid: f64,
    pub at: usize,
    /// Cutting moves that touch the part: a reading within [`STANDOFF`]
    /// of the skin, or under it.
    pub touching: usize,
}

fn sub(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn len(a: Point3) -> f64 {
    a.dot(a).sqrt()
}

fn lerp(a: Point3, b: Point3, u: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u, a.z + (b.z - a.z) * u)
}

/// The signed depth of `(q, z)` (lateral, axial; tip at the origin)
/// under one body: its flat part reaches `q <= flat`, its corner of
/// radius `c` stands on that, its bottom at `z0`.
fn body(q: f64, z: f64, (flat, c, z0): (f64, f64, f64)) -> f64 {
    let z = z - z0;
    if q <= flat && z >= c {
        (flat - q).min(z - c) + c
    } else {
        c - (q - flat).max(0.0).hypot((c - z).max(0.0))
    }
}

/// The tool frame at `tip` along the unit `a`: lateral distance, height.
struct Frame {
    tip: Point3,
    a: Point3,
    e1: Point3,
    e2: Point3,
}

impl Frame {
    fn new(tip: Point3, a: Point3) -> Self {
        let pick = if a.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
        let k = pick.dot(a);
        let e1 = Point3::new(pick.x - a.x * k, pick.y - a.y * k, pick.z - a.z * k);
        let e1 = Point3::new(e1.x / len(e1), e1.y / len(e1), e1.z / len(e1));
        Frame { tip, a, e1, e2: a.cross(e1) }
    }

    /// (x, y, z) of `p`: across, across, along.
    fn local(&self, p: Point3) -> (f64, f64, f64) {
        let d = sub(p, self.tip);
        (d.dot(self.e1), d.dot(self.e2), d.dot(self.a))
    }
}

impl Cut {
    fn bodies(&self) -> ([(f64, f64, f64, f64); 2], usize) {
        let flute = (self.r - self.corner, self.corner, 0.0, self.r);
        let shank = (self.shank_r, 0.0, self.flute, self.shank_r);
        (([flute, shank]), if self.shank_r > self.r { 2 } else { 1 })
    }

    /// The signed depth of the point `(x, y, z)` in the tool frame.
    fn depth(&self, (x, y, z): (f64, f64, f64)) -> f64 {
        let q = x.hypot(y);
        let (b, n) = self.bodies();
        b[..n].iter().map(|&(f, c, z0, _)| body(q, z, (f, c, z0))).fold(f64::NEG_INFINITY, f64::max)
    }

    /// The deepest point of the facet `v` (tool frame) read over `best`,
    /// by the bound and the split.
    fn facet(&self, v: [(f64, f64, f64); 3], d: [f64; 3], best: &mut f64, level: u32) {
        let edge = [(0, 1), (1, 2), (2, 0)].iter().map(|&(i, j)| ((v[i].0 - v[j].0).powi(2) + (v[i].1 - v[j].1).powi(2) + (v[i].2 - v[j].2).powi(2)).sqrt()).fold(0.0, f64::max);
        let top = v.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);
        let near = lateral(v);
        let lip = d.iter().copied().fold(f64::NEG_INFINITY, f64::max) + edge;
        let (b, n) = self.bodies();
        let bound = b[..n].iter().map(|&(_, _, z0, rho)| (top - z0).min(rho - near)).fold(f64::NEG_INFINITY, f64::max).min(lip);
        if bound <= best.max(FLOOR) + DUST {
            return;
        }
        if edge < EDGE || level > 40 {
            return;
        }
        let mid = |i: usize, j: usize| ((v[i].0 + v[j].0) * 0.5, (v[i].1 + v[j].1) * 0.5, (v[i].2 + v[j].2) * 0.5);
        let (m01, m12, m20) = (mid(0, 1), mid(1, 2), mid(2, 0));
        let (d01, d12, d20) = (self.depth(m01), self.depth(m12), self.depth(m20));
        *best = best.max(d01).max(d12).max(d20);
        for (t, dt) in [
            ([v[0], m01, m20], [d[0], d01, d20]),
            ([m01, v[1], m12], [d01, d[1], d12]),
            ([m20, m12, v[2]], [d20, d12, d[2]]),
            ([m01, m12, m20], [d01, d12, d20]),
        ] {
            self.facet(t, dt, best, level + 1);
        }
    }

    /// The deepest point of `facets` under the cutter at `tip` along `a`,
    /// not read under [`AIR`].
    pub fn deepest_at(&self, tip: Point3, a: Point3, facets: &[Triangle]) -> f64 {
        let f = Frame::new(tip, a);
        let mut best = AIR;
        for t in facets {
            let v = [f.local(t.a), f.local(t.b), f.local(t.c)];
            let d = v.map(|p| self.depth(p));
            best = d.iter().copied().fold(best, f64::max);
            self.facet(v, d, &mut best, 0);
        }
        best
    }
}

/// The nearest lateral distance of the facet `v` (tool frame) from the
/// cutter's axis: 0 when the axis passes through it.
fn lateral(v: [(f64, f64, f64); 3]) -> f64 {
    let p = v.map(|q| (q.0, q.1));
    let cross = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
    let s = [cross(p[0], p[1]), cross(p[1], p[2]), cross(p[2], p[0])];
    if s.iter().all(|&x| x >= 0.0) || s.iter().all(|&x| x <= 0.0) {
        return 0.0;
    }
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx * dx + dy * dy;
        let u = if l > 0.0 { (-(a.0 * dx + a.1 * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        (a.0 + dx * u).hypot(a.1 + dy * u)
    };
    seg(p[0], p[1]).min(seg(p[1], p[2])).min(seg(p[2], p[0]))
}

/// The pose blend the controller holds at share `u`.
fn blend(a0: Point3, a1: Point3, u: f64) -> Point3 {
    let l = lerp(a0, a1, u);
    let n = len(l);
    Point3::new(l.x / n, l.y / n, l.z / n)
}

/// The deepest reading of `path` over `facets`, each move read every
/// `step` mm of the furthest cutter point's travel.
pub fn read(path: &Toolpath, facets: &[Triangle], cut: &Cut, step: f64) -> Reading {
    let boxes: Vec<[f64; 6]> = facets
        .iter()
        .map(|t| [t.a.x.min(t.b.x).min(t.c.x), t.a.y.min(t.b.y).min(t.c.y), t.a.z.min(t.b.z).min(t.c.z), t.a.x.max(t.b.x).max(t.c.x), t.a.y.max(t.b.y).max(t.c.y), t.a.z.max(t.b.z).max(t.c.z)])
        .collect();
    let span = boxes.iter().fold(0.0f64, |m, b| m.max(b[3] - b[0]).max(b[4] - b[1]).max(b[5] - b[2]));
    let wide = cut.r.max(cut.shank_r);
    let read_move = |i: usize| {
        let m = &path.moves[i];
        let to = m.axis.map(|a| Point3::new(a[0], a[1], a[2])).expect("a posed program");
        let from = i.checked_sub(1).and_then(|k| path.moves[k].axis).map_or(to, |a| Point3::new(a[0], a[1], a[2]));
        // The facets the cutter can reach over the move: its column up
        // the part's whole span from either end.
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (tip, a) in [(m.from, from), (m.to, to), (m.from, to), (m.to, from)] {
            for h in [0.0, span] {
                let p = [tip.x + a.x * h, tip.y + a.y * h, tip.z + a.z * h];
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k] - wide);
                    hi[k] = hi[k].max(p[k] + wide);
                }
            }
        }
        let near: Vec<Triangle> = facets.iter().zip(&boxes).filter(|(_, b)| (0..3).all(|k| b[k] <= hi[k] && b[k + 3] >= lo[k])).map(|(t, _)| *t).collect();
        if near.is_empty() {
            return AIR;
        }
        let lever = near.iter().flat_map(|t| [t.a, t.b, t.c]).map(|v| len(sub(v, m.from)).max(len(sub(v, m.to)))).fold(0.0, f64::max);
        let turn = from.dot(to).clamp(-1.0, 1.0).acos();
        let n = ((len(sub(m.to, m.from)) + lever * turn) / step).ceil().clamp(1.0, 1e6) as usize;
        (0..=n).map(|k| k as f64 / n as f64).map(|u| cut.deepest_at(lerp(m.from, m.to, u), blend(from, to, u), &near)).fold(AIR, f64::max)
    };
    let depths: Vec<f64> = (0..path.moves.len()).into_par_iter().map(read_move).collect();
    let mut out = Reading { cut: AIR, rapid: AIR, at: 0, touching: 0 };
    for (i, (m, deepest)) in path.moves.iter().zip(depths).enumerate() {
        if m.kind == MoveKind::Rapid {
            out.rapid = out.rapid.max(deepest);
        } else {
            if deepest > out.cut {
                (out.cut, out.at) = (deepest, i);
            }
            out.touching += usize::from(deepest >= -STANDOFF);
        }
    }
    out
}
