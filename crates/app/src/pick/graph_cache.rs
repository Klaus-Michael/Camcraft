//! The pick graph's caches (#692 step 2, #6582): by content (the facets'
//! digest and the source partition's) and by the mounted facet allocation
//! (a pointer compare on a hit). Moved out of `feature_graph` unchanged
//! but for the partition in the keys.
//!
//! Provenance: our own memo over our own graph; no vendor material.

use std::sync::Arc;

use crate::geometry::Triangle;

use super::feature_graph::{FeatureGraph, feature_graph_in, tiling};
use super::source_partition::SourcePartition;

/// A content cache key: the facets' digest and the partition's, if any.
type GraphKey = (u64, Option<u64>);

thread_local! {
    /// Cap-8 MRU of graphs keyed by the facets' content digest, the same
    /// key and policy as `model::features_of_local` (pure fuel: a miss
    /// only recomputes), plus the digest of the source partition: the same
    /// facets with and without one never share a graph (#6582).
    static GRAPH_CACHE: std::cell::RefCell<Vec<(GraphKey, Arc<FeatureGraph>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// [`feature_graph`], memoized by content - what a per-frame hover calls.
#[must_use]
pub fn feature_graph_cached(tris: &[Triangle]) -> Arc<FeatureGraph> {
    feature_graph_cached_in(tris, None)
}

/// [`feature_graph_in`], memoized by content and partition.
#[must_use]
pub fn feature_graph_cached_in(tris: &[Triangle], part: Option<&SourcePartition>) -> Arc<FeatureGraph> {
    if tris.is_empty() {
        return Arc::new(FeatureGraph::default());
    }
    let part = tiling(part, tris);
    let key = (crate::model::facet_key(tris), part.map(SourcePartition::digest));
    GRAPH_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, _)| *k == key) {
            let entry = cache.remove(i);
            cache.push(entry.clone());
            return entry.1;
        }
        let g = Arc::new(feature_graph_in(tris, part));
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push((key, g.clone()));
        g
    })
}

/// One shared-cache entry: the mesh allocation (weak), the partition it
/// was built with (held, so its record cannot be freed and its address
/// used again while the entry stands) and its graph.
type SharedEntry = (std::sync::Weak<[Triangle]>, Option<SourcePartition>, Arc<FeatureGraph>);

thread_local! {
    /// Graphs keyed by the facet allocation itself (#692 step 2): an
    /// entity's `Facets` is an immutable `Arc<[Triangle]>` that every
    /// landing replaces, so a live allocation at the same address IS the
    /// same geometry. Entries whose mesh is gone are dropped on the next
    /// call; a hit costs a pointer compare, never a re-hash of the facets.
    static SHARED_CACHE: std::cell::RefCell<Vec<SharedEntry>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// [`feature_graph_cached`] for a mounted mesh, memoized by its shared
/// allocation first - what the per-frame hover pick calls for every body.
#[must_use]
pub fn feature_graph_shared(tris: &Arc<[Triangle]>) -> Arc<FeatureGraph> {
    feature_graph_shared_in(tris, None)
}

/// [`feature_graph_shared`] with the mesh's source faces (#6582): a hit
/// needs the same facet allocation AND the same partition record.
#[must_use]
pub fn feature_graph_shared_in(tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) -> Arc<FeatureGraph> {
    if tris.is_empty() {
        return Arc::new(FeatureGraph::default());
    }
    // The pair is immutable. Validate the tiling on a miss in
    // feature_graph_cached_in, not again on every pointer event.
    if let Some(g) = shared(tris, part) {
        return g;
    }
    let g = feature_graph_cached_in(tris, part);
    install(tris, part, &g);
    g
}

pub(super) fn shared(tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) -> Option<Arc<FeatureGraph>> {
    let key = Arc::downgrade(tris);
    let same = |p: &Option<SourcePartition>| match (p, part) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(b),
        _ => false,
    };
    SHARED_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.retain(|(w, _, _)| w.strong_count() > 0);
        let i = cache.iter().position(|(w, p, _)| w.ptr_eq(&key) && same(p))?;
        let entry = cache.remove(i);
        let g = entry.2.clone();
        cache.push(entry); // MRU bump
        Some(g)
    })
}

pub(super) fn install(tris: &Arc<[Triangle]>, part: Option<&SourcePartition>, g: &Arc<FeatureGraph>) {
    let key = Arc::downgrade(tris);
    SHARED_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.push((key, part.cloned(), g.clone()));
    });
}
