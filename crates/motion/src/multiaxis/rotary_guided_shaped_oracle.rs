//! The gouge checker of the Rotary Guided flat-tool tests (#7523 slice
//! 3) and the parts it reads: a cloud of points on the facets against
//! the cutter's own shape, with none of the seat's code.
//!
//! Provenance: our own fixtures; the depth of a point under the skin of
//! a cylinder with a rounded corner is elementary geometry.

use std::collections::HashMap;

use super::*;

/// The bars' length along x, mm.
pub(super) const L: f64 = 24.0;

/// A prism along x from 0 to [`L`] over the closed section `poly` (star
/// shaped about the axis, counter-clockwise in (y, z)), its ends capped.
pub(super) fn prism(poly: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::new();
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        t.push(Triangle::new(p(0.0, a), p(0.0, b), p(L, b)));
        t.push(Triangle::new(p(0.0, a), p(L, b), p(L, a)));
        t.push(Triangle::new(p(0.0, (0.0, 0.0)), p(0.0, b), p(0.0, a)));
        t.push(Triangle::new(p(L, (0.0, 0.0)), p(L, a), p(L, b)));
    }
    t
}

/// The section of an ellipse of half-axes `a` (y) and `b` (z), `n` sides.
pub(super) fn ellipse(a: f64, b: f64, n: usize) -> Vec<(f64, f64)> {
    (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| (a * t.cos(), b * t.sin())).collect()
}

/// A circle of radius 8 cut flat at `z = 6`.
pub(super) fn flatted() -> Vec<(f64, f64)> {
    let s = 28.0f64.sqrt();
    cut_top(|(_, z)| z < 6.0, &[(s, 6.0), (-s, 6.0)])
}

/// A circle of radius 8 with a key on top, 4 wide, to `z = 10`.
pub(super) fn keyed() -> Vec<(f64, f64)> {
    let (y0, z0) = (2.0, 60.0f64.sqrt());
    cut_top(|(y, z)| !(z > 0.0 && y.abs() < y0), &[(y0, z0), (y0, 10.0), (-y0, 10.0), (-y0, z0)])
}

/// The 96 sides of a circle of radius 8 that `keep` keeps, with `top`
/// put in where the turn passes the top (a quarter turn).
pub(super) fn cut_top(keep: impl Fn((f64, f64)) -> bool, top: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let circle = ellipse(8.0, 8.0, 96);
    let (before, after) = circle.split_at(24);
    let mut out: Vec<(f64, f64)> = before.iter().copied().filter(|&q| keep(q)).collect();
    out.extend_from_slice(top);
    out.extend(after.iter().copied().filter(|&q| keep(q)));
    out
}

/// A bar about x: radius 6 from 0 to 14, radius 9 from 14 to [`L`], `n`
/// sides, the wall between them and both ends capped.
pub(super) fn stepped(n: usize) -> Vec<Triangle> {
    let ring = |r: f64, x: f64, k: usize| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(x, r * a.cos(), r * a.sin())
    };
    let mut t = Vec::new();
    for (x0, r0, x1, r1) in [(0.0, 6.0, 14.0, 6.0), (14.0, 6.0, 14.0, 9.0), (14.0, 9.0, L, 9.0)] {
        for k in 0..n {
            let (a, b, c, d) = (ring(r0, x0, k), ring(r0, x0, k + 1), ring(r1, x1, k + 1), ring(r1, x1, k));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    for k in 0..n {
        t.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), ring(6.0, 0.0, k + 1), ring(6.0, 0.0, k)));
        t.push(Triangle::new(Point3::new(L, 0.0, 0.0), ring(9.0, L, k), ring(9.0, L, k + 1)));
    }
    t
}

/// A guide along the whole bar at height `h` over the axis, azimuth `az`,
/// turning `turn` radians over its length.
pub(super) fn guide(h: f64, az: f64, turn: f64) -> Vec<Vec<Point3>> {
    let pts = (0..=24)
        .map(|k| {
            let u = k as f64 / 24.0;
            let a = az + turn * u;
            Point3::new(-2.0 + (L + 4.0) * u, h * a.cos(), h * a.sin())
        })
        .collect();
    vec![pts]
}

/// The points of the facets, their edges and their faces, no further
/// apart than `gap`, filed in cells of [`CELL`] mm.
pub(super) struct Cloud(HashMap<[i64; 3], Vec<Point3>>);

const CELL: f64 = 1.0;
/// How far up the cutter the cloud is read, mm: past the tallest wall
/// of the parts here.
const HIGH: f64 = 6.0;

impl Cloud {
    pub(super) fn of(mesh: &[Triangle], gap: f64) -> Self {
        let mut cells: HashMap<[i64; 3], Vec<Point3>> = HashMap::new();
        for t in mesh {
            let n = ((dist(t.a, t.b).max(dist(t.b, t.c)).max(dist(t.c, t.a))) / gap).ceil().max(1.0) as usize;
            for i in 0..=n {
                for j in 0..=n - i {
                    let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                    let p = Point3::new(
                        t.a.x + (t.b.x - t.a.x) * u + (t.c.x - t.a.x) * v,
                        t.a.y + (t.b.y - t.a.y) * u + (t.c.y - t.a.y) * v,
                        t.a.z + (t.b.z - t.a.z) * u + (t.c.z - t.a.z) * v,
                    );
                    cells.entry(key(p)).or_default().push(p);
                }
            }
        }
        Cloud(cells)
    }

    /// The deepest any point lies under the skin of `cut` at `tip`, `a`,
    /// up to [`HIGH`] over its tip.
    pub(super) fn under(&self, cut: &ShapedCutter, tip: Point3, a: Point3) -> f64 {
        let top = along(tip, [a.x, a.y, a.z], HIGH);
        let reach = cut.radius + 0.5;
        let lo = key(Point3::new(tip.x.min(top.x) - reach, tip.y.min(top.y) - reach, tip.z.min(top.z) - reach));
        let hi = key(Point3::new(tip.x.max(top.x) + reach, tip.y.max(top.y) + reach, tip.z.max(top.z) + reach));
        let mut worst = 0.0f64;
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                for k in lo[2]..=hi[2] {
                    for &p in self.0.get(&[i, j, k]).map_or(&[][..], Vec::as_slice) {
                        worst = worst.max(under_skin(cut, tip, a, p));
                    }
                }
            }
        }
        worst
    }
}

pub(super) fn key(p: Point3) -> [i64; 3] {
    [(p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64, (p.z / CELL).floor() as i64]
}

/// How deep `p` lies under the skin of the cutter standing at `tip`
/// along `a` (its flute and corner, no wider shank): 0 outside it.
pub(super) fn under_skin(cut: &ShapedCutter, tip: Point3, a: Point3, p: Point3) -> f64 {
    let d = p - tip;
    let z = d.dot(a);
    let q = (d.dot(d) - z * z).max(0.0).sqrt();
    let (side, flat) = (cut.radius - q, cut.radius - cut.corner);
    if z <= 0.0 || side <= 0.0 {
        return 0.0;
    }
    if q > flat && z < cut.corner {
        return (cut.corner - (q - flat).hypot(cut.corner - z)).max(0.0);
    }
    side.min(z)
}

/// The deepest the cutter goes into the part over the feeds and over the
/// rapids of `path`, every move read every `gap` of its tip's travel and
/// of its rim's turn. A pose whose tip stands outside the part's largest
/// radius `rho`, leaning out along its own radial, holds all the cutter
/// outside that radius: it is not read.
pub(super) fn deepest(cut: &ShapedCutter, path: &Toolpath, cloud: &Cloud, gap: f64, rho: f64) -> (f64, f64) {
    let (mut feed, mut rapid) = (0.0f64, 0.0f64);
    let mut held: Option<Point3> = None;
    for m in &path.moves {
        let to = p3(m.axis.expect("every move is posed"));
        let from = held.unwrap_or(to);
        let n = ((dist(m.from, m.to) + 2.0 * cut.radius * dist(from, to)) / gap).ceil().clamp(1.0, 20_000.0) as usize;
        for k in 0..=n {
            let u = k as f64 / n as f64;
            let (tip, a) = (lerp(m.from, m.to, u), slerp(from, to, u));
            let h = tip.y.hypot(tip.z);
            if h > rho + 1e-6 && a.x.abs() < 1e-9 && (a.y * tip.y + a.z * tip.z) / h > 1.0 - 1e-12 {
                continue;
            }
            let got = cloud.under(cut, tip, a);
            if m.kind == MoveKind::Rapid {
                rapid = rapid.max(got);
            } else {
                feed = feed.max(got);
            }
        }
        held = Some(to);
    }
    (feed, rapid)
}

/// The part's largest radius about x.
pub(super) fn rho_of(mesh: &[Triangle]) -> f64 {
    mesh.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| p.y.hypot(p.z)).fold(0.0, f64::max)
}

/// The share of the feed moves' ends where the cutter, moved in by
/// `by` along its pose, meets the part: where it rests on it.
pub(super) fn resting(cut: &ShapedCutter, path: &Toolpath, cloud: &Cloud, by: f64, over: f64) -> f64 {
    let ends: Vec<(Point3, Point3)> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.y.hypot(m.to.z) < over)
        .map(|m| (m.to, p3(m.axis.expect("posed"))))
        .collect();
    let met = ends.iter().filter(|(tip, a)| cloud.under(cut, along(*tip, [a.x, a.y, a.z], -by), *a) > 0.0).count();
    met as f64 / ends.len().max(1) as f64
}

/// The parts this slice is read on.
/// A named part and its guides.
pub(super) type Part = (&'static str, Vec<Triangle>, Vec<Vec<Point3>>);

pub(super) fn parts() -> Vec<Part> {
    vec![
        ("round, straight guide", prism(&ellipse(8.0, 8.0, 64)), guide(9.0, 0.0, 0.0)),
        ("round, twisting guide", prism(&ellipse(8.0, 8.0, 64)), guide(9.0, 0.0, 1.2)),
        ("oval", prism(&ellipse(8.0, 5.5, 64)), guide(9.0, 0.0, 0.0)),
        ("flatted", prism(&flatted()), guide(9.0, 0.3, 0.0)),
        ("keyed, guide on the key's edge", prism(&keyed()), vec![vec![Point3::new(0.0, 2.0, 10.0), Point3::new(L, 2.0, 10.0)]]),
        ("stepped", stepped(64), guide(10.0, 0.0, 0.0)),
    ]
}
