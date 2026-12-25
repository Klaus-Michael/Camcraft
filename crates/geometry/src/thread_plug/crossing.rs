//! Post-condition of the thread plug (#6374): no new facet crosses another
//! facet of the model. The end loops keep their clearance inside an end face
//! (`fill`), but a feature between the two end faces, for example a hole that
//! stops inside a crest, is in no end loop. Provenance: the segment-plane and
//! same-side tests and the bounding volume hierarchy with median splits are
//! textbook (Ericson, "Real-Time Collision Detection", 2005, ch. 5 and 6).
//!
//! Contact is no crossing: two bodies can stand on each other. A crossing
//! needs an edge with an end on each side of the other facet, both more than
//! [`CONTACT_MM`] off its plane, and that goes through it more than that
//! inside its sides. So the neighbours of a facet on the closed surface do not
//! cross it. An edge through the common side of two facets is found the other
//! way round: that side is an edge too, and it goes through the facets there. One hierarchy is built, over the new facets (they
//! are few), and each other facet asks it one time.

use super::loops::{scale, unit};
use super::PlugThread;
use crate::geometry::{Point3, Triangle};

/// An edge this near to a facet's plane or to one of its sides touches it, mm.
const CONTACT_MM: f64 = 1e-6;
/// Facets in a leaf of the hierarchy.
const LEAF: usize = 4;

type Box3 = ([f64; 3], [f64; 3]);

fn corners(t: &Triangle) -> [Point3; 3] {
    [t.a, t.b, t.c]
}

fn box_of(t: &Triangle) -> Box3 {
    let mut out = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in corners(t) {
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            out.0[k] = out.0[k].min(v);
            out.1[k] = out.1[k].max(v);
        }
    }
    out
}

fn join(a: Box3, b: Box3) -> Box3 {
    ([0, 1, 2].map(|k| a.0[k].min(b.0[k])), [0, 1, 2].map(|k| a.1[k].max(b.1[k])))
}

fn meet(a: &Box3, b: &Box3) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] && b.0[k] <= a.1[k])
}

/// A node: its box, and its children or its slice of the order.
enum Node {
    Split(Box3, usize, usize),
    Leaf(Box3, std::ops::Range<usize>),
}

struct Tree {
    nodes: Vec<Node>,
    order: Vec<usize>,
    boxes: Vec<Box3>,
}

impl Tree {
    fn build(facets: &[Triangle]) -> Self {
        let boxes: Vec<Box3> = facets.iter().map(box_of).collect();
        let mut tree = Tree { nodes: Vec::new(), order: (0..facets.len()).collect(), boxes };
        if !facets.is_empty() {
            tree.split(0..facets.len());
        }
        tree
    }

    /// The depth is the logarithm of the count: each split is a median.
    fn split(&mut self, at: std::ops::Range<usize>) -> usize {
        let whole = self.order[at.clone()].iter().map(|&i| self.boxes[i]).fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), join);
        let id = self.nodes.len();
        self.nodes.push(Node::Leaf(whole, at.clone()));
        if at.len() > LEAF {
            let axis = (0..3).max_by(|&a, &b| (whole.1[a] - whole.0[a]).total_cmp(&(whole.1[b] - whole.0[b]))).unwrap_or(0);
            let half = at.len() / 2;
            let boxes = &self.boxes;
            let mid = |i: &usize| boxes[*i].0[axis] + boxes[*i].1[axis];
            self.order[at.clone()].select_nth_unstable_by(half, |a, b| mid(a).total_cmp(&mid(b)));
            let left = self.split(at.start..at.start + half);
            let right = self.split(at.start + half..at.end);
            self.nodes[id] = Node::Split(whole, left, right);
        }
        id
    }

    /// The first facet whose box meets `q` and that `hit` takes.
    fn find(&self, q: &Box3, hit: impl Fn(usize) -> bool) -> Option<usize> {
        let mut stack = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(n) = stack.pop() {
            match &self.nodes[n] {
                Node::Split(b, l, r) if meet(b, q) => stack.extend([*l, *r]),
                Node::Leaf(b, at) if meet(b, q) => {
                    if let Some(&i) = self.order[at.clone()].iter().find(|&&i| meet(&self.boxes[i], q) && hit(i)) {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Whether the edge `p`-`q` goes through the facet `t`. A facet without an
/// area has no plane and is crossed by nothing.
fn pierces(p: Point3, q: Point3, t: &Triangle) -> bool {
    let Some(n) = unit((t.b - t.a).cross(t.c - t.a)) else { return false };
    let (dp, dq) = ((p - t.a).dot(n), (q - t.a).dot(n));
    if !(dp.min(dq) < -CONTACT_MM && dp.max(dq) > CONTACT_MM) {
        return false;
    }
    let x = p - scale(p - q, dp / (dp - dq));
    let inside = |a: Point3, b: Point3| {
        let e = b - a;
        e.cross(x - a).dot(n) > CONTACT_MM * e.dot(e).sqrt()
    };
    inside(t.a, t.b) && inside(t.b, t.c) && inside(t.c, t.a)
}

fn cross(s: &Triangle, t: &Triangle) -> bool {
    let (a, b) = (corners(s), corners(t));
    (0..3).any(|k| pierces(a[k], a[(k + 1) % 3], t) || pierces(b[k], b[(k + 1) % 3], s))
}

/// The thread of `threads` whose new facets cross a facet of `others`, or
/// `None`. `new` are the facets that the plug of `threads` added.
pub fn crossing<'a>(threads: &[PlugThread], new: &[Triangle], others: impl IntoIterator<Item = &'a Triangle>) -> Option<u32> {
    let tree = Tree::build(new);
    let hit = others.into_iter().find_map(|o| tree.find(&box_of(o), |i| cross(&new[i], o)))?;
    // A new facet has a corner on the bore circle of its thread.
    let off = |t: &PlugThread| {
        let d = unit(t.axis_dir).unwrap_or(Point3::ZERO);
        let r = corners(&new[hit]).map(|p| {
            let w = p - t.axis_origin;
            let w = w - scale(d, w.dot(d));
            (w.dot(w).sqrt() - t.bore_radius).abs()
        });
        r.into_iter().fold(f64::INFINITY, f64::min)
    };
    threads.iter().min_by(|a, b| off(a).total_cmp(&off(b))).map(|t| t.id)
}
