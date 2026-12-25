//! The Geometry section's chip list, built when its input changes and read
//! from a cache on every other frame (#7693, crates/ui/AGENTS.md "Frame
//! cost"). Building it walks the world - every pick resolves its entity
//! and its feature to describe it - so a still frame that rebuilt the list
//! paid one world scan per pick. The key is the input: the pick list, the
//! operation kind (the rotary group walk behind a chip's side name), the
//! display unit, the two revisions the world's own writers bump
//! (`model::geometry_revision`, `model::model_revision`), and the document
//! edit revision for the writes that are none of those (a DXF profile's
//! data, a rename). One slot, replaced, so it never grows.
//!
//! Provenance: our own frame cache; no vendor material consulted.

use std::mem::Discriminant;
use std::sync::{Arc, Mutex};

use camcraft_app::operation::{GeoSel, OpParams};
use camcraft_app::units::Unit;

use crate::state::GeoChip;

/// What a build read, borrowed for the comparison so a hit allocates
/// nothing.
pub(crate) struct ChipKey<'a> {
    pub(crate) geo: &'a [GeoSel],
    pub(crate) kind: Discriminant<OpParams>,
    pub(crate) unit: Unit,
    pub(crate) geometry: u64,
    pub(crate) model: u64,
    pub(crate) doc: u64,
}

/// One built list and the exact inputs it was built from.
struct Kept {
    geo: Vec<GeoSel>,
    kind: Discriminant<OpParams>,
    unit: Unit,
    geometry: u64,
    model: u64,
    doc: u64,
    chips: Arc<Vec<GeoChip>>,
}

#[derive(Default)]
struct Inner {
    kept: Option<Kept>,
    builds: u64,
}

/// The chip list of the open operation's pick list.
#[derive(Default)]
pub(crate) struct GeoChipCache {
    inner: Mutex<Inner>,
}

impl GeoChipCache {
    /// The chips this key was built for, or `build`'s result stored under
    /// it. The build runs outside the lock: it reads the world and takes a
    /// while on a long pick list.
    pub(crate) fn read(
        &self,
        key: ChipKey<'_>,
        build: impl FnOnce() -> Vec<GeoChip>,
    ) -> Vec<GeoChip> {
        if let Some(hit) = self.hit(&key) {
            return hit;
        }
        let chips = build();
        let mut inner = lock(self);
        inner.builds = inner.builds.saturating_add(1);
        inner.kept = Some(Kept {
            geo: key.geo.to_vec(),
            kind: key.kind,
            unit: key.unit,
            geometry: key.geometry,
            model: key.model,
            doc: key.doc,
            chips: Arc::new(chips.clone()),
        });
        chips
    }

    /// The kept list, when every input still matches.
    fn hit(&self, key: &ChipKey<'_>) -> Option<Vec<GeoChip>> {
        let inner = lock(self);
        let kept = inner.kept.as_ref()?;
        (kept.geo.as_slice() == key.geo
            && kept.kind == key.kind
            && kept.unit == key.unit
            && kept.geometry == key.geometry
            && kept.model == key.model
            && kept.doc == key.doc)
            .then(|| kept.chips.as_ref().clone())
    }

    /// How many chip lists this cache built (the counter pin).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> u64 {
        lock(self).builds
    }
}

fn lock(cache: &GeoChipCache) -> std::sync::MutexGuard<'_, Inner> {
    cache.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
