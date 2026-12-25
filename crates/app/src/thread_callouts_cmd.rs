//! Replace modeled threads with tap-drill bores, and restore them (#6374,
//! slice S6a): one command, one undo step. The new facets land through
//! `UpdateModel`, so the operations of the model go stale, a stock copied
//! from the model follows, and undo puts the facets, the revision and the
//! record back exactly. A model without its thread is never half changed: the
//! geometry is built and checked before the command exists.
//!
//! Provenance: our own command pattern over `thread_callouts`; no vendor
//! material consulted.

use std::sync::Arc;

use crate::commands::{Command, CommandError, History, UpdateModel};
use crate::model;
use crate::modeled_threads::{self, Read};
use crate::thread_callouts::{Entity, Original, Replaced, ThreadCallout, World};

pub struct EditThreadCallouts {
    label: String,
    inner: UpdateModel,
    changed: Vec<ThreadCallout>,
}

fn invalid(name: &str, why: impl std::fmt::Display) -> CommandError {
    CommandError::Invalid(format!("'{name}': {why}"))
}

/// The model by name, refused when it is not a part model.
fn part(world: &World, name: &str) -> Result<Entity, CommandError> {
    let entity = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    if !model::is_model(world, &entity) {
        return Err(invalid(name, "not a model"));
    }
    if crate::fixture::def_of(world, &entity).is_some() {
        return Err(invalid(name, "a fixture keeps its modeled threads: only a part model can have them replaced"));
    }
    Ok(entity)
}

/// The ids, each one time; an empty or repeated list is refused.
fn distinct(name: &str, ids: &[u32]) -> Result<(), CommandError> {
    if ids.is_empty() {
        return Err(invalid(name, "no thread is named"));
    }
    match ids.iter().enumerate().find(|(i, id)| ids[..*i].contains(id)) {
        Some((_, id)) => Err(invalid(name, format!("thread {id} is named twice"))),
        None => Ok(()),
    }
}

impl EditThreadCallouts {
    /// Replace the modeled threads `ids` of `name`, all or none. Only a
    /// thread whose state is `ready` is replaced, at the thread that the
    /// tables gave it.
    pub fn replace(world: &World, name: &str, ids: &[u32]) -> Result<Self, CommandError> {
        let entity = part(world, name)?;
        distinct(name, ids)?;
        let (record, replaced) = match modeled_threads::read(world, &entity) {
            Read::NotStep => return Err(invalid(name, "it has no STEP text: only a STEP model is scanned for modeled threads")),
            Read::Missing => return Err(invalid(name, "threads not checked: run detect_threads first")),
            Read::Record { ranges_valid: false, .. } => return Err(invalid(name, "the model changed since its threads were detected; import the file again")),
            Read::Record { record, replaced, .. } => (record, replaced),
        };
        let (original, mut callouts) = match replaced {
            Some(r) => (Arc::clone(&r.original), r.callouts.clone()),
            None => (Arc::new(Original::of(world, &entity, record).map_err(|e| invalid(name, e))?), Vec::new()),
        };
        let mut changed = Vec::with_capacity(ids.len());
        for &id in ids {
            if let Some(c) = callouts.iter().find(|c| c.id == id) {
                return Err(invalid(name, format!("thread {id} ({}) is replaced already", c.label())));
            }
            changed.push(original.callout(id).map_err(|e| invalid(name, e))?);
        }
        callouts.extend(changed.iter().cloned());
        let label = format!("Replace {} in '{name}'", count(ids.len()));
        Self::land(world, name, label, original, callouts, changed)
    }

    /// Put the modeled threads `ids` of `name` back, all or none. Callouts that
    /// no longer match the facets hold the post; the way out is to restore all
    /// of them, which gives the original model.
    pub fn restore(world: &World, name: &str, ids: &[u32]) -> Result<Self, CommandError> {
        let entity = part(world, name)?;
        distinct(name, ids)?;
        let replaced = modeled_threads::raw(world, &entity).and_then(|r| r.replaced).ok_or_else(|| invalid(name, "it has no replaced thread"))?;
        if crate::thread_callouts::of(world, &entity).is_none() && replaced.callouts.iter().any(|c| !ids.contains(&c.id)) {
            return Err(invalid(name, "its replaced threads do not match its facets: restore all of them"));
        }
        let mut changed = Vec::with_capacity(ids.len());
        for &id in ids {
            changed.push(replaced.callout(id).cloned().ok_or_else(|| invalid(name, format!("thread {id} is not replaced")))?);
        }
        let callouts = replaced.callouts.iter().filter(|c| !ids.contains(&c.id)).cloned().collect();
        let label = format!("Restore {} in '{name}'", count(ids.len()));
        Self::land(world, name, label, Arc::clone(&replaced.original), callouts, changed)
    }

    fn land(world: &World, name: &str, label: String, original: Arc<Original>, mut callouts: Vec<ThreadCallout>, changed: Vec<ThreadCallout>) -> Result<Self, CommandError> {
        callouts.sort_by_key(|c| c.id);
        let built = original.build(&callouts).map_err(|e| invalid(name, e))?;
        let replaced = (!callouts.is_empty()).then(|| Arc::new(Replaced { original, callouts }));
        let inner = UpdateModel::new(world, name, built.mesh)?.keeping_fidelity().keeping_plate().with_brep_faces(built.brep_faces).with_callouts(built.record, replaced);
        Ok(EditThreadCallouts { label, inner, changed })
    }

    /// The callouts that this command adds or takes away.
    #[must_use]
    pub fn changed(&self) -> &[ThreadCallout] {
        &self.changed
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Execute as one labelled undo step.
    pub fn run(self, history: &mut History, world: &World) {
        history.begin_group(self.label.clone());
        history.execute(world, self);
        history.commit_group();
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 modeled thread".to_owned() } else { format!("{n} modeled threads") }
}

impl std::fmt::Debug for EditThreadCallouts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditThreadCallouts").field("label", &self.label).field("changed", &self.changed).finish_non_exhaustive()
    }
}

impl Command for EditThreadCallouts {
    fn apply(&self, world: &World) {
        self.inner.apply(world);
    }

    fn invert(&self, world: &World) {
        self.inner.invert(world);
    }
}
