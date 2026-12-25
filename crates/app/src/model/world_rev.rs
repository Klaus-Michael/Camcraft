//! The two revision counters a display cache keys on (#7693): the
//! geometry revision, moved by every facet landing ([`super::set_facets`])
//! and by a pinned restore ([`super::set_rev`]), and the model revision,
//! moved when a named entity appears or goes ([`super::spawn`],
//! [`super::remove`]). The writer invalidates; a reader that caches what it
//! derives keys on these, never on a document counter alone (crates/ui/
//! AGENTS.md, "Frame cost"). Both are plain counters, are never read for
//! truth, and are safe to over-bump - a bump only costs a rebuild.
//!
//! Provenance: our own counters over our own world doors; no vendor
//! material consulted.

use std::cell::Cell;

thread_local! {
    static GEOMETRY: Cell<u64> = const { Cell::new(0) };
    static MODEL: Cell<u64> = const { Cell::new(0) };
}

/// Moved by every write that changes an entity's geometry: a landing, or
/// a revision pinned together with the bytes it carried.
#[must_use]
pub fn geometry_revision() -> u64 {
    GEOMETRY.with(Cell::get)
}

/// Moved when an entity is created or destroyed - the named world a
/// display read resolves names against.
#[must_use]
pub fn model_revision() -> u64 {
    MODEL.with(Cell::get)
}

pub(super) fn facet_landed() {
    GEOMETRY.with(|n| n.set(n.get().saturating_add(1)));
}

pub(super) fn entity_moved() {
    MODEL.with(|n| n.set(n.get().saturating_add(1)));
}
