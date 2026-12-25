//! The content key of the caches whose entries name facets by position
//! (`features_of_local`, `pick::graph_cache`). #8488: they used
//! `feature::digest_of`, which leaves out the order of the facets and of the
//! corners of each facet. The same triangles in another order, or turned
//! inside out, then got the face map of the mesh that came first.
//! Provenance: our own memo key over our own mesh; no vendor material.

use std::hash::{DefaultHasher, Hasher};

use crate::geometry::Triangle;

/// A digest of `tris` as they stand: each coordinate, in order. Two meshes
/// with the same key have the same facet at each position.
#[must_use]
pub(crate) fn facet_key(tris: &[Triangle]) -> u64 {
    let mut h = DefaultHasher::new();
    h.write_usize(tris.len());
    for p in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for v in [p.x, p.y, p.z] {
            h.write_u64(v.to_bits());
        }
    }
    h.finish()
}
