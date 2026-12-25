//! #8072: the self-made part and the exact-distance measures of the 3D
//! Finish stock to leave pins. Provenance: our own geometry.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::stock_sim::dist_seg_tri;

/// The part's top: a slab at z 10 with a hemisphere (radius 10, centre
/// (-15, 0)) on it and a round groove (radius 8, axis along Y at x 15)
/// in it.
fn height(x: f64, y: f64) -> f64 {
    let d2 = (x + 15.0).powi(2) + y * y;
    let dome = (100.0 - d2).max(0.0).sqrt();
    let groove = (64.0 - (x - 15.0).powi(2)).max(0.0).sqrt();
    10.0 + dome - groove
}

/// The part, 60 x 30: the height field on a 1 mm grid.
pub fn part() -> Mesh {
    solid(30, 15, height)
}

/// The same shapes at half size, 28 x 14, for the test that cuts it once
/// for each pattern: a hemisphere of radius 5 and a groove of radius 5.
pub fn small_part() -> Mesh {
    solid(14, 7, |x, y| 10.0 + (25.0 - (x + 7.0).powi(2) - y * y).max(0.0).sqrt() - (25.0 - (x - 7.0).powi(2)).max(0.0).sqrt())
}

/// A closed solid over x -hx..hx, y -hy..hy under `z`: a flat bottom at
/// z 0 on the same 1 mm grid, and side walls.
fn solid(hx: usize, hy: usize, z: impl Fn(f64, f64) -> f64) -> Mesh {
    let (nx, ny, x0, y0) = (2 * hx, 2 * hy, -(hx as f64), -(hy as f64));
    let top = |i: usize, j: usize| Point3::new(x0 + i as f64, y0 + j as f64, z(x0 + i as f64, y0 + j as f64));
    let bot = |i: usize, j: usize| Point3::new(x0 + i as f64, y0 + j as f64, 0.0);
    let mut t = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            let (a, b, c, d) = (top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
            let (a, b, c, d) = (bot(i, j), bot(i + 1, j), bot(i + 1, j + 1), bot(i, j + 1));
            t.push(Triangle::new(a, c, b));
            t.push(Triangle::new(a, d, c));
        }
    }
    let mut wall = |p: [(usize, usize); 2]| {
        let (a, b) = (top(p[0].0, p[0].1), top(p[1].0, p[1].1));
        let (c, d) = (bot(p[1].0, p[1].1), bot(p[0].0, p[0].1));
        t.push(Triangle::new(a, d, c));
        t.push(Triangle::new(a, c, b));
    };
    for i in 0..nx {
        wall([(i + 1, 0), (i, 0)]);
        wall([(i, ny), (i + 1, ny)]);
    }
    for j in 0..ny {
        wall([(0, j), (0, j + 1)]);
        wall([(nx, j + 1), (nx, j)]);
    }
    Mesh::from_facets(t)
}

/// The ball centres of every cutting move: tips lifted by `r`.
pub fn centre_segments(path: &Toolpath, r: f64) -> Vec<(Point3, Point3)> {
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + r);
    path.moves.iter().filter(|m: &&Move| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(0.002)).map(|(a, b)| (up(a), up(b))).collect()
}

/// The smallest exact distance of the centre segments to the model,
/// less `r`: the thinnest stock the path leaves anywhere. Facets are
/// binned by XY so only those within reach are read.
pub fn thinnest(segs: &[(Point3, Point3)], facets: &[Triangle], r: f64) -> f64 {
    let reach = r + 1.0;
    let bins = Bins::of(facets.iter().map(|t| (t.a.x.min(t.b.x).min(t.c.x), t.a.x.max(t.b.x).max(t.c.x), t.a.y.min(t.b.y).min(t.c.y), t.a.y.max(t.b.y).max(t.c.y))));
    let mut best = f64::INFINITY;
    for &(a, b) in segs {
        for i in bins.near(a.x.min(b.x) - reach, a.x.max(b.x) + reach, a.y.min(b.y) - reach, a.y.max(b.y) + reach) {
            best = best.min(dist_seg_tri(a, b, &facets[i]) - r);
        }
    }
    best
}

/// Items binned by their XY boxes on a 2 mm grid over x -40..40, y -25..25.
struct Bins(Vec<Vec<usize>>);

impl Bins {
    const CELL: f64 = 2.0;
    const NX: usize = 40;
    const NY: usize = 25;
    fn cell(x: f64, y: f64) -> (usize, usize) {
        let i = ((x + 40.0) / Self::CELL).floor().clamp(0.0, (Self::NX - 1) as f64) as usize;
        let j = ((y + 25.0) / Self::CELL).floor().clamp(0.0, (Self::NY - 1) as f64) as usize;
        (i, j)
    }
    fn of(boxes: impl Iterator<Item = (f64, f64, f64, f64)>) -> Self {
        let mut v = vec![Vec::new(); Self::NX * Self::NY];
        for (k, (x0, x1, y0, y1)) in boxes.enumerate() {
            let ((i0, j0), (i1, j1)) = (Self::cell(x0, y0), Self::cell(x1, y1));
            for i in i0..=i1 {
                for j in j0..=j1 {
                    v[i * Self::NY + j].push(k);
                }
            }
        }
        Bins(v)
    }
    fn near(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<usize> {
        let ((i0, j0), (i1, j1)) = (Self::cell(x0, y0), Self::cell(x1, y1));
        let mut out: Vec<usize> = (i0..=i1).flat_map(|i| (j0..=j1).flat_map(move |j| self.0[i * Self::NY + j].iter().copied())).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

fn dist_point_seg(p: Point3, a: Point3, b: Point3) -> f64 {
    let (ab, ap) = ((b.x - a.x, b.y - a.y, b.z - a.z), (p.x - a.x, p.y - a.y, p.z - a.z));
    let l2 = ab.0 * ab.0 + ab.1 * ab.1 + ab.2 * ab.2;
    let t = if l2 > 0.0 { ((ap.0 * ab.0 + ap.1 * ab.1 + ap.2 * ab.2) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let q = (a.x + t * ab.0 - p.x, a.y + t * ab.1 - p.y, a.z + t * ab.2 - p.z);
    (q.0 * q.0 + q.1 * q.1 + q.2 * q.2).sqrt()
}

/// The ground classes the measure reads, by a top facet's centroid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    Convex,
    Steep,
    Concave,
    Flat,
    /// The slab's vertical sides.
    Wall,
}

fn ground_of(x: f64, y: f64) -> Option<Ground> {
    if x.abs() > 29.999 || y.abs() > 14.999 {
        return Some(Ground::Wall);
    }
    if y.abs() > 11.0 {
        return None;
    }
    let d = ((x + 15.0).powi(2) + y * y).sqrt();
    match () {
        _ if d < 6.0 => Some(Ground::Convex),
        _ if (8.0..9.4).contains(&d) => Some(Ground::Steep),
        _ if (x - 15.0).abs() < 5.0 => Some(Ground::Concave),
        // Clear of the dome's foot, where a 1/2 in ball's corner shadow ends.
        _ if (1.0..5.0).contains(&x) => Some(Ground::Flat),
        _ => None,
    }
}

/// Per ground class, the (min, max) stock standing on the model's top
/// facets (sampled at their centroids): the exact distance to the
/// nearest ball centre, less `r`.
pub fn stock_on(segs: &[(Point3, Point3)], r: f64, ground: Ground) -> (f64, f64) {
    let mesh = part();
    let reach = r + 1.0;
    let bins = Bins::of(segs.iter().map(|(a, b)| (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y))));
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for t in mesh.facets.iter() {
        let c = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
        if c.z < 3.0 || ground_of(c.x, c.y) != Some(ground) {
            continue;
        }
        let mut near = f64::INFINITY;
        for i in bins.near(c.x - reach, c.x + reach, c.y - reach, c.y + reach) {
            let (a, b) = segs[i];
            near = near.min(dist_point_seg(c, a, b));
        }
        lo = lo.min(near - r);
        hi = hi.max(near - r);
    }
    (lo, hi)
}

/// [`centre_segments`] of a path with leaning poses: each cutting move's
/// ends stand `r` up the pose that the move holds there.
pub fn posed_centres(path: &Toolpath, r: f64) -> Vec<(Point3, Point3)> {
    let up = |p: Point3, a: [f64; 3]| Point3::new(p.x + r * a[0], p.y + r * a[1], p.z + r * a[2]);
    let (mut held, mut out) = ([0.0, 0.0, 1.0], Vec::new());
    for m in &path.moves {
        let was = held;
        held = m.axis.unwrap_or(held);
        if m.kind != MoveKind::Rapid {
            out.push((up(m.from, was), up(m.to, held)));
        }
    }
    out
}
