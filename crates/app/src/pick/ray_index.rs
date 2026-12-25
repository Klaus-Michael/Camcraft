//! Candidate filtering for the viewport ray over immutable mounted meshes.
//! Provenance: object median BVH, ray-box slab test and CamCraft's existing
//! ray_triangle tolerance. The narrow phase remains the one pick rule.

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use crate::geometry::{Point3, Triangle};

type Xyz = [f64; 3];

#[derive(Clone, Copy)]
struct Bounds {
    lo: Xyz,
    hi: Xyz,
}

impl Bounds {
    fn point(p: Point3) -> Self {
        let v = [p.x, p.y, p.z];
        Self { lo: v, hi: v }
    }

    fn union(mut self, other: Self) -> Self {
        for i in 0..3 {
            self.lo[i] = self.lo[i].min(other.lo[i]);
            self.hi[i] = self.hi[i].max(other.hi[i]);
        }
        self
    }

    fn meets(self, origin: Xyz, dir: Xyz, radius: f64) -> bool {
        let (mut near, mut far) = (0.0_f64, f64::INFINITY);
        for i in 0..3 {
            // The crossing test accepts barycentric coordinates just
            // outside the triangle. Leave extra room for cancellation
            // in the transform and the interval arithmetic too.
            let scale = self.lo[i].abs().max(self.hi[i].abs()).max(origin[i].abs()).max(1.0);
            let pad = radius + 1e-8 * scale;
            let a = self.lo[i] - pad - origin[i];
            let b = self.hi[i] + pad - origin[i];
            if dir[i] == 0.0 {
                if a > 0.0 || b < 0.0 {
                    return false;
                }
            } else {
                let (t, u) = (a / dir[i], b / dir[i]);
                near = near.max(t.min(u));
                far = far.min(t.max(u));
            }
        }
        near <= far
    }
}

enum Branch {
    Leaf(Vec<usize>),
    Fork(Box<[Tree; 2]>),
}

struct Tree {
    bounds: Bounds,
    branch: Branch,
}

impl Tree {
    fn build(items: &mut [(usize, Bounds)]) -> Self {
        let bounds = items.iter().map(|(_, b)| *b).reduce(Bounds::union)
            .unwrap_or_else(|| Bounds::point(Point3::ZERO));
        let branch = if items.len() <= 16 {
            Branch::Leaf(items.iter().map(|(i, _)| *i).collect())
        } else {
            let extent = |i: usize| bounds.hi[i] - bounds.lo[i];
            let axis = (0..3).max_by(|&i, &j| extent(i).total_cmp(&extent(j))).unwrap_or(0);
            let middle = items.len() / 2;
            let centre = |b: Bounds| b.lo[axis] * 0.5 + b.hi[axis] * 0.5;
            items.select_nth_unstable_by(middle, |a, b| centre(a.1).total_cmp(&centre(b.1)));
            let (left, right) = items.split_at_mut(middle);
            Branch::Fork(Box::new([Self::build(left), Self::build(right)]))
        };
        Self { bounds, branch }
    }

    fn collect(&self, origin: Xyz, dir: Xyz, radius: f64, out: &mut Vec<usize>) {
        if self.bounds.meets(origin, dir, radius) {
            match &self.branch {
                Branch::Leaf(is) => out.extend_from_slice(is),
                Branch::Fork(nodes) => {
                    for n in nodes.iter() {
                        n.collect(origin, dir, radius, out);
                    }
                }
            }
        }
    }

    fn candidates(&self, o: Point3, d: Point3, radius: f64) -> Vec<usize> {
        let mut out = Vec::new();
        self.collect([o.x, o.y, o.z], [d.x, d.y, d.z], radius, &mut out);
        // Keep equal-depth winners and stable feature ties in source order.
        out.sort_unstable();
        out
    }
}

type Entry<T> = (Weak<T>, Arc<Tree>);

thread_local! {
    static MESHES: RefCell<Vec<Entry<[Triangle]>>> = const { RefCell::new(Vec::new()) };
}

fn index<T: ?Sized>(cache: &RefCell<Vec<Entry<T>>>, input: &Arc<T>, make: impl FnOnce() -> Tree) -> Arc<Tree> {
    let key = Arc::downgrade(input);
    let mut entries = cache.borrow_mut();
    entries.retain(|(w, _)| w.strong_count() > 0);
    if let Some((_, tree)) = entries.iter().find(|(w, _)| w.ptr_eq(&key)) {
        return Arc::clone(tree);
    }
    // No limit by number: a hover reads each body in turn, so a limit would make every index
    // again from the first body past it on. An index goes with its mesh.
    let tree = Arc::new(make());
    entries.push((key, Arc::clone(&tree)));
    tree
}

/// The order of the surviving facets is exactly that of the source slice.
/// The index is local to the mesh. The live pose transforms each ray first.
pub(super) fn facets(tris: &Arc<[Triangle]>, o: Point3, d: Point3) -> impl Iterator<Item = (usize, &Triangle)> {
    let candidates = if tris.len() <= 64 {
        None
    } else {
        let tree = MESHES.with(|cache| index(cache, tris, || {
            mesh_tree(tris)
        }));
        Some(tree.candidates(o, d, 0.0))
    };
    (0..if candidates.is_some() { 0 } else { tris.len() })
        .chain(candidates.into_iter().flatten())
        .filter_map(|i| tris.get(i).map(|t| (i, t)))
}

use super::feature_graph::FeatureGraph;
use super::feature_pick::PickBody;
use crate::geometry::{quat_conjugate, quat_rotate_point, transform_inverse_point};

thread_local! {
    static EDGES: RefCell<Vec<Entry<FeatureGraph>>> = const { RefCell::new(Vec::new()) };
    static POINTS: RefCell<Vec<Entry<FeatureGraph>>> = const { RefCell::new(Vec::new()) };
    static ARCS: RefCell<Vec<Entry<FeatureGraph>>> = const { RefCell::new(Vec::new()) };
}

/// Bound the perspective snap cone by a cylinder out to the farthest
/// possible point of the body. The caller still tests the exact radius
/// at each depth. All three tables are owned by one immutable graph.
pub(super) fn features(
    body: &PickBody, o: Xyz, d: Xyz, reach: &impl Fn(f64) -> f64, tier: usize,
) -> impl Iterator<Item = usize> {
    let g = &body.graph;
    let (cache, n) = match tier {
        0 => (&POINTS, g.points.len()),
        1 => (&ARCS, g.arcs.len()),
        _ => (&EDGES, g.edges.len()),
    };
    let p = |[x, y, z]: Xyz| Point3::new(x, y, z);
    let local = transform_inverse_point(p(o), body.pose.pos, body.pose.rot);
    let dir = quat_rotate_point(quat_conjugate(body.pose.rot), p(d));
    let norm = body.pose.rot.iter().map(|q| q * q).sum::<f64>();
    let candidates = if n > 64 && (norm - 1.0).abs() < 1e-12 && local.is_finite() && dir.is_finite() {
        let tree = cache.with(|entries| index(entries, g, || {
            feature_tree(g, n, tier)
        }));
        let far = [local.x, local.y, local.z].into_iter().enumerate()
            .map(|(i, v)| (tree.bounds.lo[i] - v).abs().max((tree.bounds.hi[i] - v).abs()))
            .sum::<f64>();
        let margin = 1e-8 * far.max(1.0);
        Some(tree.candidates(local, dir, reach(far + margin) + margin))
    } else {
        None
    };
    (0..if candidates.is_some() { 0 } else { n }).chain(candidates.into_iter().flatten())
}


fn mesh_tree(tris: &[Triangle]) -> Tree {
    let mut items: Vec<_> = tris.iter().enumerate()
        .filter(|(_, t)| t.a.is_finite() && t.b.is_finite() && t.c.is_finite())
        .map(|(i, t)| (i, Bounds::point(t.a).union(Bounds::point(t.b)).union(Bounds::point(t.c))))
        .collect();
    Tree::build(&mut items)
}

fn feature_tree(g: &FeatureGraph, n: usize, tier: usize) -> Tree {
    let p = |[x, y, z]: Xyz| Point3::new(x, y, z);
    let mut items: Vec<_> = (0..n).filter_map(|i| {
        let (a, b) = match tier {
            0 => { let a = g.points.get(i)?.at; (a, a) }
            1 => { let a = g.arcs.get(i)?.centre; (a, a) }
            _ => g.edge_ends(*g.edges.get(i)?)?,
        };
        Some((i, Bounds::point(p(a)).union(Bounds::point(p(b)))))
    }).collect();
    Tree::build(&mut items)
}

#[path = "prepare.rs"]
pub(super) mod prepare;
