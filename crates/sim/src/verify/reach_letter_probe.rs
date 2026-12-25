//! #7121: a random probe of law (c) for two builds - letters, bosses and holes, tools with a shank and a holder, cut-height ladders; one printed line a case (ignored: run it on the base and the head and compare) - our own fixtures.

use super::reach_letter_tests::{Job, Stroke, TAU, at, digest, engraved, region, ring, square};
use super::types::{Mode, ToolGeom, Warning};
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle, cube};

/// A 64-bit LCG, so each probe case repeats on every build.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

fn probe_tool(g: &mut Lcg) -> ToolGeom {
    let radius = g.range(0.2, 3.0);
    ToolGeom {
        radius,
        nose_radius: 0.0,
        flute_len: g.range(0.3, 6.0),
        // A neck narrower than the cutter is a band too (#852).
        shank_radius: radius * g.range(0.6, 3.0),
        shank_len: if g.next() < 0.15 { 0.0 } else { g.range(0.3, 20.0) },
        holder_radius: radius * g.range(1.5, 12.0),
        holder_len: if g.next() < 0.15 { 0.0 } else { g.range(1.0, 30.0) },
    }
}

/// A closed guide curve and the model it runs in, by kind.
fn probe_job(g: &mut Lcg, kind: usize) -> (Job, Box<dyn Fn(f64) -> Point2>) {
    let tool = probe_tool(g);
    match kind {
        0 => {
            let s = Stroke { base: g.range(2.0, 6.0), lobe: g.range(0.0, 0.8), width: g.range(0.9, 2.5), swell: g.range(0.0, 0.4) };
            let n = 12 + g.below(160);
            let depth = g.range(0.5, 4.0);
            let off = g.range(-0.4, 0.4);
            let job = Job {
                model: engraved(s, n, depth, s.base + 6.0, depth + 1.0),
                region: region(vec![ring(n, |t| s.outer(t)), ring(n, |t| s.inner(t))]),
                stock: square(s.base + 7.0),
                top: 0.0,
                tool,
                moves: Vec::new(),
                mode: Mode::Area,
            };
            (job, Box::new(move |t| at(s.mid(t) + off, t)))
        }
        1 | 2 => {
            let (w, h) = (g.range(4.0, 20.0), g.range(1.0, 10.0));
            let mut f = cube(Point3::new(-50.0, -50.0, -2.0), Point3::new(50.0, 50.0, 0.0)).facets.to_vec();
            f.extend(cube(Point3::new(-w / 2.0, -w / 2.0, 0.0), Point3::new(w / 2.0, w / 2.0, h)).facets.iter().cloned());
            if kind == 2 {
                let (w2, h2) = (w * g.range(0.3, 0.9), h + g.range(1.0, 6.0));
                f.extend(cube(Point3::new(-w2 / 2.0, -w2 / 2.0, h), Point3::new(w2 / 2.0, w2 / 2.0, h2)).facets.iter().cloned());
            }
            let gap = g.range(-1.0, 4.0) + tool.radius;
            let top = h + g.range(-1.0, 3.0);
            let job = Job { model: f, region: square(50.0), stock: square(50.0), top, tool, moves: Vec::new(), mode: Mode::Area };
            // A rounded square round the boss.
            (job, Box::new(move |t| {
                let (c, s) = (t.cos(), t.sin());
                let k = (c.abs().powi(4) + s.abs().powi(4)).powf(0.25).max(1e-9);
                Point2::new((w / 2.0 + gap) * c / k, (w / 2.0 + gap) * s / k)
            }))
        }
        _ => {
            // A plate with a wavy through hole: the pocket is the hole.
            let n = 12 + g.below(200);
            let (r0, a, lobes) = (g.range(3.0, 8.0), g.range(0.0, 1.5), (2 + g.below(5)) as f64);
            let wall = move |t: f64| r0 + a * (lobes * t).sin();
            let hole = ring(n, wall);
            let mut f = Vec::with_capacity(8 * n);
            let rim = ring(n, |_| r0 + a + 6.0);
            let p = |q: Point2, z: f64| Point3::new(q.x, q.y, z);
            for i in 0..n {
                let j = (i + 1) % n;
                let (oi, oj, ii, ij) = (rim[i], rim[j], hole[i], hole[j]);
                f.push(Triangle::new(p(oi, 0.0), p(oj, 0.0), p(ij, 0.0)));
                f.push(Triangle::new(p(oi, 0.0), p(ij, 0.0), p(ii, 0.0)));
                f.push(Triangle::new(p(oi, -3.0), p(ij, -3.0), p(oj, -3.0)));
                f.push(Triangle::new(p(oi, -3.0), p(ii, -3.0), p(ij, -3.0)));
                f.push(Triangle::new(p(oi, -3.0), p(oj, -3.0), p(oj, 0.0)));
                f.push(Triangle::new(p(oi, -3.0), p(oj, 0.0), p(oi, 0.0)));
                f.push(Triangle::new(p(ii, -3.0), p(ii, 0.0), p(ij, 0.0)));
                f.push(Triangle::new(p(ii, -3.0), p(ij, 0.0), p(ij, -3.0)));
            }
            let off = g.range(0.0, 1.5) + tool.radius;
            let job = Job { model: f, region: region(vec![hole]), stock: square(r0 + a + 7.0), top: 0.0, tool, moves: Vec::new(), mode: Mode::Area };
            (job, Box::new(move |t| at(wall(t) - off, t)))
        }
    }
}

/// A cut-height ladder along `guide`: flat laps, ramp laps (each move at
/// its own Z), helix arcs, a rapid between some levels, and some moves
/// on a leaning axis.
fn probe_moves(g: &mut Lcg, guide: &dyn Fn(f64) -> Point2, top: f64) -> Vec<Move> {
    let levels = 1 + g.below(8);
    let step = g.range(0.05, 1.5);
    let per = 8 + g.below(48);
    let z0 = top + g.range(-0.5, 0.5);
    let lean = g.next() < 0.15;
    let p = |k: usize, z: f64| {
        let q = guide(k as f64 / per as f64 * TAU);
        Point3::new(q.x, q.y, z)
    };
    let mut v = Vec::new();
    for l in 0..levels {
        let (za, zb) = (z0 - step * l as f64, z0 - step * (l + 1) as f64);
        match g.below(3) {
            0 => v.extend((0..per).map(|k| Move::new(MoveKind::Feed, p(k, zb), p(k + 1, zb), Some(500.0)))),
            1 => v.extend((0..per).map(|k| {
                let z = |k: usize| za + (zb - za) * k as f64 / per as f64;
                Move::new(MoveKind::Feed, p(k, z(k)), p(k + 1, z(k + 1)), Some(500.0))
            })),
            _ => {
                // A helix entry round the guide's start, half a turn an arc.
                let c = guide(0.0);
                let r = g.range(0.2, 1.0);
                let turns = 2 + g.below(6);
                for h in 0..turns {
                    let z = |h: usize| za + (zb - za) * h as f64 / turns as f64;
                    let side = if h % 2 == 0 { 1.0 } else { -1.0 };
                    let a = Point3::new(c.x + side * r, c.y, z(h));
                    let b = Point3::new(c.x - side * r, c.y, z(h + 1));
                    v.push(Move::new(MoveKind::Feed, a, b, Some(300.0)).with_arc(c, true));
                }
            }
        }
        if g.next() < 0.3
            && let Some(last) = v.last().map(|m| m.to)
        {
            let up = Point3::new(last.x, last.y, top + 5.0);
            v.push(Move::new(MoveKind::Rapid, last, up, None));
        }
    }
    if lean {
        for m in v.iter_mut().filter(|m| m.kind != MoveKind::Rapid) {
            if g.next() < 0.5 {
                m.axis = Some([g.range(-0.3, 0.3), g.range(-0.3, 0.3), 1.0]);
            }
        }
    }
    v
}

/// #7121 probe: random letters, bosses and holes, tools with a shank and a
/// holder, and cut-height ladders. One line a case; run it on two builds
/// and compare the lines (`PROBE7121_CASES` sets the count).
#[test]
#[ignore = "probe: run on the base and the head and compare the printed lines"]
fn probe_law_c_findings() {
    let cases: usize = std::env::var("PROBE7121_CASES").ok().and_then(|s| s.parse().ok()).unwrap_or(120);
    let mut g = Lcg(0x7121);
    let (mut total, mut part, mut stock, mut with) = (0usize, 0usize, 0usize, 0usize);
    let t = std::time::Instant::now();
    for k in 0..cases {
        let kind = g.below(4);
        let (mut job, guide) = probe_job(&mut g, kind);
        job.moves = probe_moves(&mut g, &*guide, job.top);
        if g.next() < 0.2 {
            job.mode = Mode::Boundary;
        }
        let (w, s) = job.law();
        let p = w.iter().filter(|w| matches!(w, Warning::ShankHit { part: true, .. })).count();
        let st = w.iter().filter(|w| matches!(w, Warning::ShankHit { part: false, .. })).count();
        total += w.len();
        part += p;
        stock += st;
        with += usize::from(!w.is_empty());
        println!(
            "PROBE7121 case {k} kind {kind} moves {} planes {} findings {} part {p} stock {st} digest {:016x}",
            job.moves.len(),
            s.slices,
            w.len(),
            digest(&w)
        );
    }
    println!("PROBE7121 total cases {cases} with-findings {with} findings {total} part {part} stock {stock} in {:?}", t.elapsed());
}

