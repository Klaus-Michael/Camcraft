//! #7121: law (c) on an engraved letter with a fine mesh - the part test of each walked column reads the edge index, not every edge of the pocket, and the findings stay the all-plane reference's; plus a timing harness (ignored) - our own fixtures.
//!
//! Gate map (#7121): covers camcraft_sim::verify (sample_batch, slice_index).

use super::reach::{ReachStats, band_reach_counted};
use super::reach_reference::band_reach_reference;
use super::rest::Rest;
use super::types::{Mode, ToolGeom, VerifyContext, Warning};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};

pub(super) const TAU: f64 = std::f64::consts::TAU;

/// An engraved stroke closed on itself (a letter O): its outer and inner
/// walls round the origin at angle `t`.
#[derive(Clone, Copy)]
pub(super) struct Stroke {
    pub(super) base: f64,
    pub(super) lobe: f64,
    pub(super) width: f64,
    pub(super) swell: f64,
}

impl Stroke {
    pub(super) fn outer(&self, t: f64) -> f64 {
        self.base + self.lobe * (2.0 * t).sin() + 0.5 * self.width(t)
    }
    pub(super) fn width(&self, t: f64) -> f64 {
        self.width + self.swell * (3.0 * t).sin()
    }
    pub(super) fn inner(&self, t: f64) -> f64 {
        self.outer(t) - self.width(t)
    }
    pub(super) fn mid(&self, t: f64) -> f64 {
        self.outer(t) - 0.5 * self.width(t)
    }
}

pub(super) fn at(r: f64, t: f64) -> Point2 {
    Point2::new(r * t.cos(), r * t.sin())
}

pub(super) fn ring(n: usize, r: impl Fn(f64) -> f64) -> Vec<Point2> {
    (0..n).map(|i| {
        let t = i as f64 / n as f64 * TAU;
        at(r(t), t)
    }).collect()
}

pub(super) fn region(loops: Vec<Vec<Point2>>) -> Region {
    let loops = loops.into_iter().map(|p| Loop::new(p).expect("loop")).collect();
    Region::new(loops).expect("region")
}

pub(super) fn square(h: f64) -> Region {
    region(vec![vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]])
}

/// A plate (Z -`floor`..0, radius `plate`) with the stroke engraved `depth`
/// deep. Each wall is `n` upright quads, each split by a diagonal - the
/// mesh a CAD text feature gives. Every facet faces out of the solid.
pub(super) fn engraved(s: Stroke, n: usize, depth: f64, plate: f64, floor: f64) -> Vec<Triangle> {
    let (po, so, si) = (ring(n, |_| plate), ring(n, |t| s.outer(t)), ring(n, |t| s.inner(t)));
    let p = |q: Point2, z: f64| Point3::new(q.x, q.y, z);
    let (top, deep) = (0.0, -depth);
    let mut f = Vec::with_capacity(12 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        // Plate top between the plate rim and the stroke's outer wall.
        f.push(Triangle::new(p(po[i], top), p(po[j], top), p(so[j], top)));
        f.push(Triangle::new(p(po[i], top), p(so[j], top), p(so[i], top)));
        // The stroke's floor.
        f.push(Triangle::new(p(so[i], deep), p(so[j], deep), p(si[j], deep)));
        f.push(Triangle::new(p(so[i], deep), p(si[j], deep), p(si[i], deep)));
        // The island's top inside the stroke.
        f.push(Triangle::new(p(Point2::new(0.0, 0.0), top), p(si[i], top), p(si[j], top)));
        // The stroke's outer wall faces the stroke (inward), its inner wall outward.
        f.push(Triangle::new(p(so[i], deep), p(so[i], top), p(so[j], top)));
        f.push(Triangle::new(p(so[i], deep), p(so[j], top), p(so[j], deep)));
        f.push(Triangle::new(p(si[i], deep), p(si[j], deep), p(si[j], top)));
        f.push(Triangle::new(p(si[i], deep), p(si[j], top), p(si[i], top)));
        // The plate's rim and bottom.
        f.push(Triangle::new(p(po[i], -floor), p(po[j], -floor), p(po[j], top)));
        f.push(Triangle::new(p(po[i], -floor), p(po[j], top), p(po[i], top)));
        f.push(Triangle::new(p(Point2::new(0.0, 0.0), -floor), p(po[j], -floor), p(po[i], -floor)));
    }
    f
}

/// The reported tool: a 0.79375 mm end mill, 2.38 mm of flute, a 3.175 mm shank.
fn letter_tool() -> ToolGeom {
    ToolGeom {
        radius: 0.396875,
        nose_radius: 0.0,
        flute_len: 2.38,
        shank_radius: 1.5875,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    }
}

/// Down the stroke's middle (moved `off` toward its outer wall): levels
/// `first..levels` of `step`, each a ramp lap from the level above (every move at
/// its own Z, as a helix entry gives) and a flat lap, `per` moves a lap.
fn stroke_path(s: Stroke, first: usize, levels: usize, step: f64, per: usize, off: f64) -> Vec<Move> {
    let pt = |k: usize, z: f64| {
        let t = k as f64 / per as f64 * TAU;
        let q = at(s.mid(t) + off, t);
        Point3::new(q.x, q.y, z)
    };
    let mut v = Vec::new();
    for l in first..levels {
        let (z0, z1) = (-step * l as f64, -step * (l + 1) as f64);
        for k in 0..per {
            let za = z0 + (z1 - z0) * k as f64 / per as f64;
            let zb = z0 + (z1 - z0) * (k + 1) as f64 / per as f64;
            v.push(Move::new(MoveKind::Feed, pt(k, za), pt(k + 1, zb), Some(500.0)));
        }
        for k in 0..per {
            v.push(Move::new(MoveKind::Feed, pt(k, z1), pt(k + 1, z1), Some(500.0)));
        }
    }
    v
}

pub(super) struct Job {
    pub(super) model: Vec<Triangle>,
    pub(super) region: Region,
    pub(super) stock: Region,
    pub(super) top: f64,
    pub(super) tool: ToolGeom,
    pub(super) moves: Vec<Move>,
    pub(super) mode: Mode,
}

impl Job {
    fn cx(&self) -> VerifyContext<'_> {
        VerifyContext {
            region: &self.region,
            stock: Some(&self.stock),
            model: Some(&self.model),
            tool: &self.tool,
            mode: self.mode,
            stock_top_z: self.top,
            clearance_z: self.top + 10.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            ..Default::default()
        }
    }

    pub(super) fn law(&self) -> (Vec<Warning>, ReachStats) {
        let cx = self.cx();
        let path = Toolpath { moves: self.moves.clone(), ..Toolpath::default() };
        let mut w = Vec::new();
        let s = band_reach_counted(&path, &cx, &Rest::new(&path, &cx, cx.gouge_tol, &[]), cx.gouge_tol, &mut w);
        (w, s)
    }

    fn reference(&self) -> Vec<Warning> {
        let cx = self.cx();
        let path = Toolpath { moves: self.moves.clone(), ..Toolpath::default() };
        let mut w = Vec::new();
        let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]).plane_exact();
        band_reach_reference(&path, &cx, &rest, cx.gouge_tol, &mut w);
        w
    }
}

fn letter_job(s: Stroke, n: usize, first: usize, levels: usize, per: usize) -> Job {
    Job {
        model: engraved(s, n, 2.54, s.base + 8.0, 3.0),
        region: region(vec![ring(n, |t| s.outer(t)), ring(n, |t| s.inner(t))]),
        stock: square(s.base + 9.0),
        top: 0.0,
        tool: letter_tool(),
        moves: stroke_path(s, first, levels, 0.127, per, 0.0),
        mode: Mode::Area,
    }
}

const O: Stroke = Stroke { base: 3.0, lobe: 0.5, width: 1.15, swell: 0.3 };

/// #7121: each walked column asks the part test once. On a letter whose
/// walls are 3,000 facets, the plain region test read all 6,000 pocket
/// edges each time. Through the edge index the part test reads a few
/// edges, and all the point tests of the law together read less than a
/// quarter of what the plain part test alone read. The findings are the
/// all-plane reference's, move for move.
#[test]
fn a_fine_letter_reads_its_part_test_from_the_edge_index() {
    // The last two of 20 levels: the shank's floor is under the plate top.
    let job = letter_job(O, 3000, 18, 20, 24);
    let edges: usize = job.region.loops().iter().map(|l| l.points().len()).sum();
    super::slice_index::EDGE_READS.with(|c| c.set(0));
    let (found, stats) = job.law();
    let read = super::slice_index::EDGE_READS.with(std::cell::Cell::get);
    assert!(stats.columns > 50, "the stroke walks columns: {stats:?}");
    assert!(
        // The plain test alone read `edges` for each column.
        4 * read < edges * stats.columns,
        "{read} edges read for {} columns of a {edges}-edge pocket: {stats:?}",
        stats.columns
    );
    assert!(!found.is_empty(), "the shank meets the stroke's walls below 2.38 mm");
    assert_eq!(found, job.reference(), "the findings and their order must not move");
}

/// #7121: the part test reads the pocket, not the stock. Outside the
/// pocket is part (the region's complement), even where stock stands. A
/// pass 3.5 mm in from the stock's edge, outside a pocket 10 mm in, puts
/// its 5 mm shank over the stock outline: the part, and the findings are
/// the all-plane reference's.
#[test]
fn a_shank_over_stock_outside_the_pocket_reads_the_part() {
    let pocket = region(vec![vec![Point2::new(10.0, 10.0), Point2::new(90.0, 10.0), Point2::new(90.0, 90.0), Point2::new(10.0, 90.0)]]);
    let stock = region(vec![vec![Point2::new(0.0, 0.0), Point2::new(100.0, 0.0), Point2::new(100.0, 100.0), Point2::new(0.0, 100.0)]]);
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext {
        region: &pocket,
        stock: Some(&stock),
        model: None,
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    let feed = |a: (f64, f64, f64), b: (f64, f64, f64)| Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(500.0));
    let path = Toolpath { moves: vec![feed((3.5, 30.0, 2.0), (3.5, 60.0, 2.0))], ..Toolpath::default() };
    let mut found = Vec::new();
    band_reach_counted(&path, &cx, &Rest::new(&path, &cx, cx.gouge_tol, &[]), cx.gouge_tol, &mut found);
    assert!(found.iter().any(|w| matches!(w, Warning::ShankHit { part: true, .. })), "{found:?}");
    let mut old = Vec::new();
    band_reach_reference(&path, &cx, &Rest::new(&path, &cx, cx.gouge_tol, &[]), cx.gouge_tol, &mut old);
    assert_eq!(found, old, "the findings and their order must not move");
}

/// FNV-1a over the findings as they print: one line a case, the same on
/// every build that gives the same findings.
pub(super) fn digest(w: &[Warning]) -> u64 {
    format!("{w:?}").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// #7121 timing: the engraved letter O at `LETTER7121_N` quads a wall,
/// `LETTER7121_LEVELS` levels of 0.127 mm, `LETTER7121_PER` moves a lap.
#[test]
#[ignore = "timing: run on the base and the head"]
fn time_an_engraved_letter() {
    let var = |k: &str, d: usize| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let job = letter_job(O, var("LETTER7121_N", 330), 0, var("LETTER7121_LEVELS", 20), var("LETTER7121_PER", 120));
    let t = std::time::Instant::now();
    let (w, s) = job.law();
    println!(
        "LETTER7121 facets {} moves {} law {:?} findings {} digest {:016x} {s:?}",
        job.model.len(),
        job.moves.len(),
        t.elapsed(),
        w.len(),
        digest(&w)
    );
}
