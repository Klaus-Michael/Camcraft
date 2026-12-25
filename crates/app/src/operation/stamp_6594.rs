//! The scoped salt of #6594 S3a: a 2D Chamfer or a Trace that may take its
//! loop from the exact edges of a reduced-fidelity model. It writes the
//! digest of the face table that was read, so an operation made from another
//! table, or from the mesh alone, reads Stale; and the table of a loaded
//! project, which no ride trusts, writes nothing. Every other operation, and
//! every model at full fidelity, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Write the salt into `h` where the operation may take exact edges.
pub(in crate::operation) fn write(world: &World, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let SrcRef::Selection(items) = src else { return };
    if let Some(tables) = super::exact_loop::tables(world, items, params) {
        h.write(b"exact-edge-loop-6594");
        for (name, _, digest) in tables {
            h.write(name.as_bytes());
            h.write_u64(digest);
        }
    }
}
