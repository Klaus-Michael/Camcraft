//! Per-body world bounds for the viewport furniture (#5933): the triad
//! length and the floor read every body's extent on each frame, and a
//! walk of every triangle of a large import cost milliseconds each time.
//! An entry keys on its inputs, like `frame_cache`'s vertex entries: the
//! facet allocation (a `Weak` compared by pointer, so a replaced or
//! released mesh never hits), its length and the pose bits. No document
//! counter is part of the key (crates/ui/AGENTS.md, #2238). Display only:
//! no verify, collision or post path reads it.
//! Provenance: our own per-frame scene cache; no external code or vendor
//! material.

use std::sync::{Arc, Mutex, Weak};

use camcraft_app::geometry::{Triangle, transform_point};
use camcraft_app::schema::Location;

/// The bounds of one body's finite coordinates, per axis, in the frame
/// of its pose. `any` is false when no coordinate was finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub(crate) min: [f64; 3],
    pub(crate) max: [f64; 3],
    pub(crate) any: bool,
}

impl Bounds {
    const EMPTY: Self = Self { min: [f64::MAX; 3], max: [f64::MIN; 3], any: false };

    /// The walk the callers ran on each frame before #5933, once.
    fn of(tris: &[Triangle], loc: &Location) -> Self {
        let mut b = Self::EMPTY;
        for t in tris {
            for p in [t.a, t.b, t.c] {
                let p = transform_point(p, loc.pos, loc.rot);
                for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    if v.is_finite() {
                        b.min[axis] = b.min[axis].min(v);
                        b.max[axis] = b.max[axis].max(v);
                        b.any = true;
                    }
                }
            }
        }
        b
    }

    /// The bounds of both.
    pub(crate) fn union(self, o: Self) -> Self {
        let mut b = self;
        for axis in 0..3 {
            b.min[axis] = b.min[axis].min(o.min[axis]);
            b.max[axis] = b.max[axis].max(o.max[axis]);
        }
        b.any |= o.any;
        b
    }

    /// No body yet.
    pub(crate) const fn empty() -> Self {
        Self::EMPTY
    }
}

struct Entry {
    facets: Weak<[Triangle]>,
    len: usize,
    pose: [u64; 7],
    bounds: Bounds,
    other: Option<([u64; 7], Bounds)>,
}

#[derive(Default)]
struct Inner {
    entries: Vec<Entry>,
    walks: u64,
}

/// Interior-mutable bounds cache held on `State`'s frame cache.
#[derive(Default)]
pub(crate) struct BodyExtents {
    inner: Mutex<Inner>,
}

impl BodyExtents {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The bounds of `facets` under `loc`: walked when the mesh or the
    /// pose changed, read from the cache on every other call.
    pub(crate) fn bounds(&self, facets: &Arc<[Triangle]>, loc: &Location) -> Bounds {
        let pose = crate::frame_cache::pose_bits(loc);
        let same_mesh = |e: &Entry| {
            e.facets.strong_count() > 0 && std::ptr::eq(e.facets.as_ptr(), Arc::as_ptr(facets)) && e.len == facets.len()
        };
        {
            let mut inner = self.lock();
            inner.entries.retain(|e| e.facets.strong_count() > 0);
            if let Some(e) = inner.entries.iter_mut().find(|e| same_mesh(e)) {
                if e.pose == pose {
                    return e.bounds;
                }
                if let Some((old, b)) = e.other && old == pose {
                    e.other = Some((e.pose, e.bounds));
                    e.pose = old;
                    e.bounds = b;
                    return b;
                }
            }
        }
        let bounds = crate::frame_cost::time("bounds/walk", || Bounds::of(facets, loc));
        let mut inner = self.lock();
        inner.walks = inner.walks.saturating_add(1);
        // The floor reads the setup pose and the triad the stored pose.
        // Keep both on a turned part, still bounded per live mesh.
        if let Some(e) = inner.entries.iter_mut().find(|e| same_mesh(e)) {
            e.other = Some((e.pose, e.bounds));
            e.pose = pose;
            e.bounds = bounds;
        } else {
            inner.entries.push(Entry { facets: Arc::downgrade(facets), len: facets.len(), pose, bounds, other: None });
        }
        bounds
    }

    /// How many triangle walks ran (the counter pin).
    #[cfg(test)]
    pub(crate) fn walks(&self) -> u64 {
        self.lock().walks
    }
}

/// The world bounds of `entity` under its stored pose (the bounds of
/// `model::entity_world_aabb`), from `state`'s frame cache.
pub(crate) fn world_bounds(state: &crate::state::State, entity: &flecs_ecs::prelude::Entity) -> Option<Bounds> {
    let tris = camcraft_app::model::facets_of(&state.world, entity)?;
    let loc = camcraft_app::model::transform_of(&state.world, entity).unwrap_or_default();
    Some(state.frame_cache.extents.bounds(&tris, &loc))
}

#[cfg(test)]
#[path = "body_extent_tests.rs"]
mod tests;
