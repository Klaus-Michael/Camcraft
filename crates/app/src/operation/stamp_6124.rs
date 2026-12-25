//! The scoped salt of #6124: a whole-model 3D Pocket or Multi-Axis Rough
//! that cut only above the model refuses now, and a thin stock margin
//! widens its footprint, so the path can move on unchanged inputs. Only
//! those caches read Stale once; an op on another source (the stock,
//! picked faces, a sketch) keeps its stamp. Provenance: our own staleness
//! design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use super::*;

/// Write the #6124 salt into `h` for the kinds and sources it reaches.
pub(in crate::operation) fn write(src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. }) && matches!(src, SrcRef::Entity(_)) && !skip_salt() {
        h.write(b"wall-reach-6124");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#6124): digest as a document saved before the salt did.
    static SKIP_WALL_REACH_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_WALL_REACH_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_6124_tests.rs"]
mod wall_reach_tests;
