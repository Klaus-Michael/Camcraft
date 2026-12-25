//! #7121: the one-sweep nesting test of `Region` normalization gives the
//! answer of the edge-by-edge parity test, and reads far fewer edges on a
//! long hole in a long outer loop - our own fixtures.

use super::ring::EDGE_READS;
use super::{Loop, Point2, Region};

/// A small deterministic generator (64-bit LCG), so a red case repeats.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A star-shaped loop of `n` points round (cx, cy). `grid` > 0 snaps each
/// point to a grid, which makes level edges, shared Y and repeated points.
fn star(g: &mut Lcg, n: usize, cx: f64, cy: f64, r: f64, grid: f64) -> Vec<Point2> {
    (0..n)
        .map(|i| {
            let t = (i as f64 + 0.5 * g.next()) / n as f64 * std::f64::consts::TAU;
            let rr = r * (0.4 + 0.6 * g.next());
            let (x, y) = (cx + rr * t.cos(), cy + rr * t.sin());
            if grid > 0.0 { Point2::new((x / grid).round() * grid, (y / grid).round() * grid) } else { Point2::new(x, y) }
        })
        .collect()
}

fn reads<T>(f: impl FnOnce() -> T) -> (T, usize) {
    EDGE_READS.with(|c| c.set(0));
    let out = f();
    (out, EDGE_READS.with(std::cell::Cell::get))
}

#[test]
fn the_sweep_gives_the_edge_by_edge_answer_on_random_loops() {
    let mut g = Lcg(7121);
    let (mut yes, mut no) = (0usize, 0usize);
    for case in 0..4000 {
        let grid = [0.0, 0.5, 1.0, 0.25][case % 4];
        let n = 3 + (g.next() * 60.0) as usize;
        let o = Loop { pts: star(&mut g, n, 0.0, 0.0, 10.0, grid) };
        let m = 1 + (g.next() * 40.0) as usize;
        let (cx, cy, r) = (4.0 * (g.next() - 0.5), 4.0 * (g.next() - 0.5), 8.0 * g.next() + 0.1);
        let mut pts = star(&mut g, m, cx, cy, r, grid);
        // The loop's own vertices and edge midpoints sit on the knife edge.
        if case % 3 == 0 {
            let k = (g.next() * n as f64) as usize % n;
            pts.push(o.pts[k]);
            let (a, b) = (o.pts[k], o.pts[(k + 1) % n]);
            pts.push(Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
        }
        if case % 97 == 0 {
            pts.push(Point2::new(0.0, f64::NAN));
        }
        if case % 89 == 0 {
            pts.push(Point2::new(f64::NEG_INFINITY, 0.0));
        }
        let plain = pts.iter().all(|p| o.contains_xy(*p));
        assert_eq!(o.holds_all(&pts), plain, "case {case}: {o:?} {pts:?}");
        // Every single point, too: the sweep has no first-point shortcut there.
        for p in &pts {
            assert_eq!(o.holds_all(std::slice::from_ref(p)), o.contains_xy(*p), "case {case}: {p:?}");
        }
        if plain { yes += 1 } else { no += 1 }
    }
    assert!(yes > 400 && no > 400, "both answers are exercised: {yes} {no}");
    assert!(Loop { pts: Vec::new() }.holds_all(&[]), "no point is held by every loop");
}

/// #7121: a slicer section of an engraved letter nests a long hole loop in
/// a long outer loop. The nesting test read every outer edge for every hole
/// point (4,000 x 4,000 here); the sweep reads each edge once and, for each
/// point, only the edges that cross its Y.
#[test]
fn a_long_hole_in_a_long_outer_loop_is_nested_in_one_sweep() {
    let ring = |n: usize, r: f64, wave: f64| -> Vec<Point2> {
        (0..n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::TAU;
                let rr = r + wave * (5.0 * t).sin();
                Point2::new(rr * t.cos(), rr * t.sin())
            })
            .collect()
    };
    let n = 4000;
    let loops = || {
        vec![
            Loop::new(ring(n, 15.0, 0.0)).expect("outer"),
            Loop::new(ring(n, 4.0, 1.5)).expect("hole"),
        ]
    };
    let (region, read) = reads(|| Region::from_slices(loops()));
    let region = region.expect("section");
    assert_eq!(region.loops().len(), 2, "the hole stays a hole");
    assert!(!region.contains(Point2::new(0.0, 0.0)) && region.contains(Point2::new(10.0, 0.0)));
    assert!(read <= 20 * 2 * n, "{read} edge reads for two loops of {n} points");
}
