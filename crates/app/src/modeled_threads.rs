//! The modeled threads of a STEP model (#6374, slice S3): what the import
//! scan found in the B-rep (`geometry::thread_scan`), matched to the thread
//! tables, held beside the facets. A find is a record only: nothing here
//! changes the facets, and no toolpath reads it yet.
//!
//! Provenance: our own ECS helper in the `step_source` and `source_faces`
//! pattern (#744, #3915) over the thread tables of `camcraft_tools`
//! (ISO 261, ISO 965-1, ASME B1.1). No HSMWorks material consulted.
//!
//! ## The law here
//!
//! - Only the commands that land facets on a model write it: the import,
//!   `UpdateModel` (it takes the record of the new import, or drops the old
//!   one), the duplicate and the undo of a delete.
//! - A record is stamped with the revision and the facet count that stand
//!   when it is landed. Other facets landing later make it stale: its
//!   zones (axis, radii, extent) stay true while the model comes from the
//!   same file, but its facet ranges are void ([`Read::Record::ranges_valid`]).
//! - A model with STEP text and no record, or a record that says
//!   `NotChecked`, never reads as "no threads": it reads as "threads not
//!   checked" ([`Read`], [`ThreadRecord::state`]).
//! - The replaced threads ride the same component and the same stamp, so
//!   delete, duplicate, undo and an update carry or drop both together.
//! - The project file saves the record (`modeled_threads`, no version
//!   step: `project/modeled_threads_dto.rs`).

use std::sync::Arc;

use camcraft_geometry::thread_scan::{FoundThread, ScanHand, ScanState, ThreadScan};
use camcraft_tools::thread_table::{Fit, Measured, ThreadHand, fit, label};
use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Component, Entity, World};

use crate::model;
use crate::thread_callouts::Replaced;

/// One modeled thread: the measurement, its match to the tables and the
/// texts for the rows. The match is a pure function of the measurement, so
/// a record read from a file is matched again.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeledThread {
    /// The place in the record (sorted by solid, then by axis position).
    pub id: u32,
    pub found: FoundThread,
    pub fit: Fit,
    /// "M8x1.25", "1/4-20 UNC", or the measured values for a row with no name.
    pub label: String,
    /// Why the row is not a clean, recognised, replaceable thread; empty when it is.
    pub cause: String,
}

impl ModeledThread {
    /// Match one find to the tables.
    #[must_use]
    pub fn new(id: u32, found: FoundThread) -> Self {
        let hand = |h: ScanHand| if h == ScanHand::Left { ThreadHand::Left } else { ThreadHand::Right };
        let fit = match (found.pitch_mm, found.hand, found.turns) {
            (Some(pitch_mm), Some(h), Some(turns)) => {
                fit(&Measured { pitch_mm, major_mm: found.major_mm, minor_mm: found.minor_mm, turns, hand: hand(h) })
            }
            _ => Fit::NoStandard,
        };
        let label = label_of(&fit, &found);
        let cause = cause_of(&fit, &found);
        ModeledThread { id, found, fit, label, cause }
    }

    /// The state word of the row (plan 6.5): a thread that no bore can be
    /// built for is `not_replaceable`; one that cannot be checked against a
    /// straight 60 degree thread is `not_verified`; then the match of the size.
    #[must_use]
    pub fn state(&self) -> &'static str {
        if self.found.not_replaceable.is_some() {
            "not_replaceable"
        } else if !self.found.unverified.is_empty() {
            "not_verified"
        } else {
            match self.fit {
                Fit::Recognized(_) => "ready",
                Fit::LeftHand(_) => "left_hand",
                Fit::Ambiguous(_) | Fit::NoStandard => "not_recognized",
            }
        }
    }
    /// The state and the cause that every readout gives for this find. No
    /// thread is replaceable when the facet ranges are void (other facets
    /// landed since the scan), nor when the scan did not run to its end
    /// (`incomplete` holds why): the state is then "not_replaceable".
    /// `list_threads`, `detect_threads` and the hole tags of `detect_holes`
    /// all call this, so they agree.
    #[must_use]
    pub fn state_cause(&self, ranges_valid: bool, incomplete: Option<&str>) -> (&'static str, String) {
        let unscanned = incomplete.map(|why| format!("threads not checked: {why}"));
        let stale = (!ranges_valid).then(|| "model changed since detection".to_owned());
        let cause = self.found.not_replaceable.clone().or_else(|| unscanned.clone()).or_else(|| stale.clone()).unwrap_or_else(|| self.cause.clone());
        let held = self.found.not_replaceable.is_some() || unscanned.is_some() || stale.is_some();
        (if held { "not_replaceable" } else { self.state() }, cause)
    }
}

fn label_of(fit: &Fit, f: &FoundThread) -> String {
    match fit {
        Fit::Recognized(spec) | Fit::LeftHand(spec) => label(spec),
        Fit::Ambiguous(names) => {
            let names: Vec<&str> = names.iter().map(|n| n.designation()).collect();
            format!("ambiguous: {}", names.join(" or "))
        }
        Fit::NoStandard => match (f.pitch_mm, f.hand) {
            (Some(p), Some(h)) => format!("\u{d8}{:.2} x {p:.2}, {}-hand", f.major_mm, if h == ScanHand::Left { "left" } else { "right" }),
            _ => format!("\u{d8}{:.2}, helix not measured", f.major_mm),
        },
    }
}

fn cause_of(fit: &Fit, f: &FoundThread) -> String {
    if let Some(why) = &f.not_replaceable {
        return why.clone();
    }
    if !f.unverified.is_empty() {
        return format!("not verified: {}", f.unverified.join(", "));
    }
    match fit {
        Fit::Recognized(_) => String::new(),
        Fit::LeftHand(_) => "left-hand thread".to_owned(),
        Fit::Ambiguous(_) => "not recognized: two or more standard sizes fit".to_owned(),
        Fit::NoStandard => "not recognized: fits no standard size".to_owned(),
    }
}

/// What a scan found, matched.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadRecord {
    pub state: ScanState,
    /// Millimetres per unit that was stated for a STEP file with no length unit.
    pub assumed_mm: Option<f64>,
    pub threads: Vec<ModeledThread>,
}

impl ThreadRecord {
    /// The record of one scan: each find matched, numbered in order.
    #[must_use]
    pub fn of_scan(scan: &ThreadScan) -> Self {
        let threads = scan.finds.iter().cloned().zip(0u32..).map(|(f, id)| ModeledThread::new(id, f)).collect();
        ThreadRecord { state: scan.state.clone(), assumed_mm: scan.assumed_mm, threads }
    }

    /// The cause of a scan that did not run to its end, or `None`.
    #[must_use]
    pub fn not_checked(&self) -> Option<&str> {
        match &self.state {
            ScanState::Complete => None,
            ScanState::NotChecked(why) => Some(why),
        }
    }
}

/// The record as it sits on the model: stamped with the revision and the
/// facet count it was landed with.
#[derive(Component, Debug, Clone)]
pub struct ModeledThreads {
    pub rev: u64,
    pub len: usize,
    pub record: Arc<ThreadRecord>,
    /// The threads that were replaced with a bore, and the model before that
    /// (`thread_callouts`). `record` then holds the finds with their ranges on
    /// the facets that stand now.
    pub replaced: Option<Arc<Replaced>>,
}

fn facet_count(world: &World, entity: &Entity) -> usize {
    model::facets_of(world, entity).map_or(0, |f| f.len())
}

/// Land or clear the record of `entity`'s facets. Call it after
/// `model::set_facets` and any `model::set_rev`: the record keeps the
/// revision and the facet count that stand now.
pub fn set(world: &World, entity: &Entity, record: Option<&Arc<ThreadRecord>>) {
    set_with(world, entity, record, None);
}

/// [`set`], with the callouts that made these facets.
fn set_with(world: &World, entity: &Entity, record: Option<&Arc<ThreadRecord>>, replaced: Option<&Arc<Replaced>>) {
    let view = entity.entity_view(world);
    match record {
        Some(r) => {
            view.set(ModeledThreads { rev: model::rev_of(world, entity), len: facet_count(world, entity), record: Arc::clone(r), replaced: replaced.cloned() });
        }
        None => {
            view.remove(world.component::<ModeledThreads>());
        }
    }
}

/// The record exactly as it sits, stamp included: for the commands that
/// trade it back (the undo of a delete or of an update).
#[must_use]
pub fn raw(world: &World, entity: &Entity) -> Option<ModeledThreads> {
    entity.entity_view(world).try_get::<&ModeledThreads>(|s| s.clone())
}

/// Put back a record that [`raw`] read, or clear it.
pub fn put_raw(world: &World, entity: &Entity, saved: Option<&ModeledThreads>) {
    let view = entity.entity_view(world);
    match saved {
        Some(s) => {
            view.set(s.clone());
        }
        None => {
            view.remove(world.component::<ModeledThreads>());
        }
    }
}

/// What the file loader lands: the record with the stamp the file kept.
pub fn put_loaded(world: &World, entity: &Entity, rev: u64, len: usize, record: ThreadRecord) {
    entity.entity_view(world).set(ModeledThreads { rev, len, record: Arc::new(record), replaced: None });
}

/// Land loaded callouts on facets that are already there. The callouts and the
/// geometry are made again from the original; `true` when the file says another
/// thread or holds other facets: the callouts are then kept stale, and the post
/// is held.
pub(crate) fn land_replaced(world: &World, entity: &Entity, replaced: Replaced) -> bool {
    let built = model::facets_of(world, entity).and_then(|f| replaced.proved_by(&f));
    let same = built.is_some();
    let replaced = Arc::new(replaced);
    let record = built.map_or_else(|| Arc::clone(&replaced.original.record), |b| b.record);
    let copy = Copied { record, replaced: Some(replaced), current: same };
    put_copied(world, entity, Some(&copy));
    !same
}

/// A record to copy onto another model with the same facets: the record,
/// and whether its ranges were true on the model it was read from.
#[derive(Debug, Clone)]
pub struct Copied {
    record: Arc<ThreadRecord>,
    replaced: Option<Arc<Replaced>>,
    current: bool,
}

/// Read the record of `entity` for a copy (the duplicate).
#[must_use]
pub fn copied(world: &World, entity: &Entity) -> Option<Copied> {
    let rev = model::rev_of(world, entity);
    let len = facet_count(world, entity);
    raw(world, entity).map(|s| Copied { record: s.record, replaced: s.replaced, current: s.rev == rev && s.len == len })
}

/// Land a copy on `entity`, after its facets and its revision. A record
/// that was stale stays stale on the copy: the facets are the same bytes,
/// but its ranges were void already.
pub fn put_copied(world: &World, entity: &Entity, copy: Option<&Copied>) {
    match copy {
        Some(c) if c.current => set_with(world, entity, Some(&c.record), c.replaced.as_ref()),
        Some(c) => {
            let stamp = ModeledThreads { rev: model::rev_of(world, entity).wrapping_add(1), len: facet_count(world, entity), record: Arc::clone(&c.record), replaced: c.replaced.clone() };
            entity.entity_view(world).set(stamp);
        }
        None => set(world, entity, None),
    }
}

/// What the model says of its threads.
#[derive(Debug, Clone)]
pub enum Read {
    /// A model with no STEP text (an STL, an OBJ, a SolidCraft design, a
    /// mesh handed in): it has no B-rep to scan, so it is not "not checked".
    NotStep,
    /// A model with STEP text and no record: threads not checked.
    Missing,
    /// A record. It can itself say `NotChecked`. `ranges_valid` is false
    /// when other facets landed since: the zones stand, the facet ranges
    /// are void.
    Record { record: Arc<ThreadRecord>, ranges_valid: bool, replaced: Option<Arc<Replaced>> },
}

/// The threads of `entity`, as they stand now.
#[must_use]
pub fn read(world: &World, entity: &Entity) -> Read {
    if crate::step_source::of(world, entity).is_none() {
        return Read::NotStep;
    }
    let rev = model::rev_of(world, entity);
    let len = facet_count(world, entity);
    match raw(world, entity) {
        None => Read::Missing,
        Some(s) => Read::Record { ranges_valid: s.rev == rev && s.len == len, record: s.record, replaced: s.replaced },
    }
}

/// A record that an update trades with the facets: the new one (`None`
/// drops the old one) and the old one as it sat, stamp included.
#[derive(Debug, Clone)]
pub struct Swap {
    new: Option<Arc<ThreadRecord>>,
    new_replaced: Option<Arc<Replaced>>,
    prev: Option<ModeledThreads>,
    /// The update reshapes the same facets (a repair): the record stays as it
    /// sits, and its stamp then marks the facet ranges void.
    keep: bool,
}

impl Swap {
    /// The old record of `entity`, now; the new one is none until stated.
    #[must_use]
    pub fn of(world: &World, entity: &Entity) -> Self {
        Swap { new: None, new_replaced: None, prev: raw(world, entity), keep: false }
    }

    /// State the record of the new import.
    #[must_use]
    pub fn with(mut self, new: Option<Arc<ThreadRecord>>) -> Self {
        self.new = new;
        self
    }

    /// Keep the old record (an update that reshapes the same facets).
    #[must_use]
    pub fn keeping(mut self) -> Self {
        self.keep = true;
        self
    }

    /// Land the new record, after the facets and the revision.
    pub fn apply(&self, world: &World, entity: &Entity) {
        if !self.keep {
            set_with(world, entity, self.new.as_ref(), self.new_replaced.as_ref());
        }
    }

    /// What an update says when it drops callouts; empty when it drops none.
    #[must_use]
    pub fn dropped_note(&self) -> String {
        match self.prev.as_ref().and_then(|p| p.replaced.as_ref()) {
            Some(r) if !self.keep && self.new_replaced.is_none() => {
                format!("; {} thread callout(s) removed: the new mesh has its modeled threads again", r.callouts.len())
            }
            _ => String::new(),
        }
    }

    /// State the finds and the callouts of a mesh that `thread_callouts`
    /// built. They replace the record that `keeping` keeps.
    #[must_use]
    pub(crate) fn with_callouts(mut self, record: Arc<ThreadRecord>, replaced: Option<Arc<Replaced>>) -> Self {
        self.new = Some(record);
        self.new_replaced = replaced;
        self.keep = false;
        self
    }

    /// Put the old record back, after the old facets and revision.
    pub fn invert(&self, world: &World, entity: &Entity) {
        put_raw(world, entity, self.prev.as_ref());
    }
}
