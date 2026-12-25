//! DetectThreads (#6374, slice S4): land a fresh scan record of the modeled
//! threads on a STEP model, as one undo step. It changes no facet: the scan
//! is a read of the model's own STEP text, and the record lands only when
//! the facets that the scan was made on are the facets that the model holds
//! now (`mcp::detect_threads` checks that before it builds the command).
//! Undo puts the record back as it sat, stamp included, or no record.
//!
//! Provenance: our own command pattern over `modeled_threads`; no vendor
//! material consulted.

use std::sync::Arc;


use crate::commands::{Command, CommandError, History};
use crate::model;
use crate::modeled_threads::{self, ModeledThreads, ThreadRecord};
use crate::thread_callouts::World;

#[derive(Debug, Clone)]
pub struct DetectThreads {
    name: String,
    record: Arc<ThreadRecord>,
    prev: Option<ModeledThreads>,
}

impl DetectThreads {
    /// Refused by name: a missing entity, an entity that is not a model, a
    /// model with no STEP text.
    pub fn new(world: &World, name: &str, record: Arc<ThreadRecord>) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        if !model::is_model(world, &entity) {
            return Err(CommandError::Invalid(format!("'{name}' is not a model")));
        }
        if crate::step_source::of(world, &entity).is_none() {
            return Err(CommandError::Invalid(format!("'{name}' has no STEP text: only a STEP model is scanned for modeled threads")));
        }
        if modeled_threads::raw(world, &entity).is_some_and(|t| t.replaced.is_some()) {
            return Err(CommandError::Invalid(format!("'{name}' has replaced modeled threads: restore them before a new scan")));
        }
        Ok(DetectThreads { name: name.to_string(), record, prev: modeled_threads::raw(world, &entity) })
    }

    #[must_use]
    pub fn label(&self) -> String {
        format!("Detect threads in '{}'", self.name)
    }

    /// Execute as one labelled undo step.
    pub fn run(self, history: &mut History, world: &World) {
        history.begin_group(self.label());
        history.execute(world, self);
        history.commit_group();
    }
}

impl Command for DetectThreads {
    fn apply(&self, world: &World) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            modeled_threads::set(world, &e, Some(&self.record));
        }
    }

    fn invert(&self, world: &World) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            modeled_threads::put_raw(world, &e, self.prev.as_ref());
        }
    }
}
