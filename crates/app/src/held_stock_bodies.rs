//! Does steel stand inside an uncut stock (#8305)? Each body of the steel by
//! itself: a vise is two jaws and a bed, not the box round them.
//! Provenance: our own geometry; the shells of a mesh are joined by their shared
//! corners (union-find), and a convex body is cut by its planes
//! (Sutherland-Hodgman), which is textbook.

use std::collections::BTreeMap;

use camcraft_sim::fixture_mesh::FixtureMesh;

use super::{Held, Uncut};
use crate::geometry::{Aabb, Point3, Triangle, cube};

/// A convex body: its planes with the normals out (`n . p = at`), and its middle.
struct Convex {
    planes: Vec<(Point3, f64)>,
    middle: Point3,
}

/// More planes than this are a curved body: the scan reads it.
const PLANES: usize = 64;
/// Two planes nearer than this are one, and a corner nearer than this is on its plane, mm.
const SAME: f64 = 1e-6;

impl Held {
    /// Does steel with these `facets` stand in the uncut stock, deeper than
    /// `allow`? `None`: this cannot tell, and a scan must.
    pub(crate) fn entered_by(&self, facets: &[Triangle], allow: f64) -> Option<bool> {
        match self.kept.whole.as_ref()? {
            Uncut::Box(b) => {
                let block = Convex::of(&cube(b.min, b.max).facets)?;
                if block.entered_by(facets, allow) {
                    return Some(true);
                }
                // The whole stock in the steel: only a scan can say it of an open mesh.
                (!around(facets, block.middle)).then_some(false).or_else(|| FixtureMesh::build(facets).is_ok().then_some(true))
            }
            // This mesh is closed: a stock that is not has no exact faces, and is not kept
            // as its own surface (`uncut`). So one line tells in from out.
            Uncut::Mesh(stock) => {
                let mut told = true;
                let room = bounds(stock)?;
                for shell in shells(facets) {
                    let Some(body) = Convex::of(&shell) else {
                        // The body of a chuck is under the stock: nothing to scan.
                        told &= bounds(&shell).is_some_and(|b| apart(&b, &room, allow));
                        continue;
                    };
                    if body.entered_by(stock, allow) || around(stock, body.middle) {
                        return Some(true);
                    }
                }
                told.then_some(false)
            }
        }
    }
}

/// The box round these facets.
fn bounds(facets: &[Triangle]) -> Option<Aabb> {
    let mut all = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = all.next()?;
    Some(all.fold(Aabb { min: first, max: first }, |b, p| Aabb {
        min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
        max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
    }))
}

/// Do two boxes share no more than `allow` in one direction?
fn apart(a: &Aabb, b: &Aabb, allow: f64) -> bool {
    let shared = |p: f64, q: f64, r: f64, v: f64| q.min(v) - p.max(r);
    let least = shared(a.min.x, a.max.x, b.min.x, b.max.x).min(shared(a.min.y, a.max.y, b.min.y, b.max.y)).min(shared(a.min.z, a.max.z, b.min.z, b.max.z));
    least <= allow
}

impl Convex {
    /// The convex body that a closed shell is; `None` for each other shape.
    fn of(shell: &[Triangle]) -> Option<Self> {
        let corners = || shell.iter().flat_map(|t| [t.a, t.b, t.c]);
        let count = 3.0 * shell.len() as f64;
        let sum = corners().fold(Point3::ZERO, |o, p| Point3::new(o.x + p.x, o.y + p.y, o.z + p.z));
        let middle = Point3::new(sum.x / count, sum.y / count, sum.z / count);
        let mut planes: Vec<(Point3, f64)> = Vec::new();
        for t in shell {
            let (u, v) = (minus(t.b, t.a), minus(t.c, t.a));
            let n = Point3::new(u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x);
            let long = dot(n, n).sqrt();
            if long <= SAME * SAME {
                continue; // no area, no side
            }
            let mut n = Point3::new(n.x / long, n.y / long, n.z / long);
            // Out of the middle, whatever way the facets turn.
            if dot(n, middle) > dot(n, t.a) {
                n = Point3::new(-n.x, -n.y, -n.z);
            }
            let at = dot(n, t.a);
            if planes.iter().any(|(m, d)| (d - at).abs() <= SAME && dot(minus(*m, n), minus(*m, n)) <= SAME * SAME) {
                continue;
            }
            if planes.len() == PLANES || corners().any(|p| dot(n, p) > at + SAME) {
                return None;
            }
            planes.push((n, at));
        }
        // Closed too: the dearer question last.
        (planes.len() > 3 && FixtureMesh::build(shell).is_ok()).then_some(Self { planes, middle })
    }

    /// Does a surface come into the body, past `allow` from each of its sides?
    fn entered_by(&self, facets: &[Triangle], allow: f64) -> bool {
        facets.iter().any(|t| {
            let mut poly = vec![t.a, t.b, t.c];
            self.planes.iter().all(|(n, at)| {
                poly = under(&poly, *n, at - allow);
                !poly.is_empty()
            })
        })
    }
}

fn minus(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// What of `poly` has `n . p <= at`.
fn under(poly: &[Point3], n: Point3, at: f64) -> Vec<Point3> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (dp, dq) = (dot(n, p) - at, dot(n, q) - at);
        if dp <= 0.0 {
            out.push(p);
        }
        if (dp < 0.0 && dq > 0.0) || (dp > 0.0 && dq < 0.0) {
            let f = dp / (dp - dq);
            out.push(Point3::new(p.x + f * (q.x - p.x), p.y + f * (q.y - p.y), p.z + f * (q.z - p.z)));
        }
    }
    out
}

/// Is the point inside this surface? The facets over it are counted, those that
/// look up less those that look down, so that two bodies that overlap are steel
/// and a hollow is none. The line is a little beside the point: it meets no edge of
/// a drawn block.
fn around(facets: &[Triangle], p: Point3) -> bool {
    let (x, y) = (p.x + 1.234_567e-3, p.y + 2.345_678e-3);
    let over = facets.iter().map(|t| {
        let side = |a: Point3, b: Point3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let (u, v, w) = (side(t.b, t.c), side(t.c, t.a), side(t.a, t.b));
        let all = u + v + w;
        let up = u > 0.0 && v > 0.0 && w > 0.0;
        let down = u < 0.0 && v < 0.0 && w < 0.0;
        if !(up || down) || (u * t.a.z + v * t.b.z + w * t.c.z) / all <= p.z {
            0
        } else if up {
            1
        } else {
            -1
        }
    });
    over.sum::<i32>() != 0
}

/// The number that stands for the group of corner `i`.
fn root(up: &[usize], mut i: usize) -> usize {
    while up[i] != i {
        i = up[i];
    }
    i
}

/// The connected parts of a mesh: facets that share a corner.
fn shells(facets: &[Triangle]) -> Vec<Vec<Triangle>> {
    let mut ids = BTreeMap::<[u64; 3], usize>::new();
    let mut up: Vec<usize> = Vec::new();
    let mut corner = |p: Point3, up: &mut Vec<usize>| {
        *ids.entry([p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())).or_insert_with(|| {
            up.push(up.len());
            up.len() - 1
        })
    };
    let of: Vec<[usize; 3]> = facets.iter().map(|t| [corner(t.a, &mut up), corner(t.b, &mut up), corner(t.c, &mut up)]).collect();
    for [a, b, c] in &of {
        for (p, q) in [(a, b), (b, c)] {
            let (p, q) = (root(&up, *p), root(&up, *q));
            up[p.max(q)] = p.min(q);
        }
    }
    let mut out = BTreeMap::<usize, Vec<Triangle>>::new();
    for (t, [a, _, _]) in facets.iter().zip(&of) {
        out.entry(root(&up, *a)).or_default().push(*t);
    }
    out.into_values().collect()
}
