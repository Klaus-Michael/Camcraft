//! Record a failed generation on its operation (#4480), as one undo step.
//!
//! Provenance: our own domain model (design note of #4480), following the
//! same command pattern as the generate/clear siblings.

use flecs_ecs::prelude::{ComponentId, Entity, World};

use crate::commands::{Command, CommandError, History};
use crate::model;
use crate::operation::{self, GenFailure, GenStamp};

/// Write why a generation failed, with the stamp of the inputs it read.
/// The old cache stays on screen for reference, but its success stamp is
/// cleared: the record makes the operation read `Failed` while the inputs
/// keep that stamp, and `Stale` after any edit, also an edit back to the
/// inputs of the old cache, a second failure that replaces this record,
/// or a reader that does not know the record. Only a successful
/// generation stamps a cache again. Undo puts the earlier record (usually
/// none) and the earlier success stamp back.
pub struct RecordGenerationFailure {
    name: String,
    /// #4444 S2: the operation's entity when the record was made.
    entity: Entity,
    prev: Option<GenFailure>,
    /// The success stamp of the old cache before this record.
    prev_stamp: Option<GenStamp>,
    next: GenFailure,
}

/// Set the stored success stamp of the operation `entity` to `stamp`.
fn set_success_stamp(world: &World, entity: &flecs_ecs::prelude::Entity, stamp: Option<GenStamp>) {
    if let Some(mut op) = model::operation_of(world, entity)
        && op.stamp != stamp
    {
        op.stamp = stamp;
        entity.entity_view(world).set(op);
    }
}

/// The refusal in the generator's words, without the generic prefix.
fn reason(err: &CommandError) -> String {
    match err {
        CommandError::Machining(msg)
        | CommandError::MachiningAt { msg, .. }
        | CommandError::MachiningGhost { msg, .. }
        | CommandError::MachiningField { msg, .. } => msg.clone(),
        other => other.to_string(),
    }
}

impl RecordGenerationFailure {
    /// The record for the refusal `err` of the generation of `name`.
    /// Refused when `name` is no operation, or when the same record is
    /// already stored (an undo step that changes nothing is a dead Ctrl+Z).
    pub fn new(world: &World, name: &str, err: &CommandError) -> Result<Self, CommandError> {
        let live = model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .and_then(|op| operation::op_stamp(world, &op, name));
        Self::for_inputs(world, name, err, live)
    }

    /// As [`new`](Self::new), for a run that read the inputs with the
    /// stamp `read` (a background run: staged earlier than it fails). A
    /// failure is a record about the inputs it saw, so it is refused when
    /// the operation's inputs have changed since (`Invalid`). Inputs that
    /// cannot be stamped (`read` is `None`: the stock or the source is
    /// gone) get no record either: nothing could tell later whether it
    /// still applies. The refusal itself is still shown by the caller.
    pub fn for_inputs(world: &World, name: &str, err: &CommandError, read: Option<GenStamp>) -> Result<Self, CommandError> {
        Self::for_target(world, name, err, read, None)
    }

    /// #4444 S2: as [`for_inputs`](Self::for_inputs), also refused when
    /// `staged` is not the operation's live entity (it was deleted and
    /// re-created with the same name while the run was out).
    fn for_target(world: &World, name: &str, err: &CommandError, read: Option<GenStamp>, staged: Option<Entity>) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        if staged.is_some_and(|s| s != entity) {
            return Err(CommandError::Invalid(format!("'{name}' was re-created while it generated: no failure recorded for the new operation")));
        }
        let op = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        let live = operation::op_stamp(world, &op, name);
        if live != read {
            return Err(CommandError::Invalid(format!("'{name}' changed while it generated: no failure recorded for the new inputs")));
        }
        let Some(stamp) = read else {
            return Err(CommandError::Invalid(format!("'{name}': its inputs are incomplete, so no failure is recorded")));
        };
        let next = GenFailure {
            stamp,
            message: reason(err),
            // A spot that is not a finite point is no spot (a file could
            // not hold it): the record keeps the reason without it.
            at: err.location().map(|p| [p.x, p.y, p.z]).filter(|p| p.iter().all(|c| c.is_finite())),
            ahead: operation::rest_op::ahead_not_ready(world, name, &op),
            // #6442: a label that a file cannot hold is no field (the
            // loader refuses it), so the record keeps the reason without it.
            field: err.field().filter(|f| crate::project::field_ok(f)).map(std::sync::Arc::from),
        };
        let prev = operation::failure_of(world, &entity);
        if prev.as_ref() == Some(&next) && op.stamp.is_none() {
            return Err(CommandError::Invalid(format!("'{name}' already records this failure")));
        }
        Ok(Self { name: name.to_string(), entity, prev, prev_stamp: op.stamp, next })
    }
}

/// The inputs that a refused generation read (#6876).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenRead {
    /// The run read the operation's live inputs, here and now.
    Now,
    /// A staged run: the stamp taken when it staged, before its worker ran.
    At(Option<GenStamp>),
    /// #4444 S2: a staged run with its target: the stamp and the entity
    /// that staged (`StagedGeneration::read`).
    Staged { stamp: Option<GenStamp>, entity: Entity },
}

/// #6876: the one landing of a refused generation for each surface (the
/// GUI, MCP, the CLI and scripts). The refusal goes on the operation as
/// one undo step, so the operation reads `Failed` and the post refuses
/// its old cache (#4480). No record is written when the operation is
/// gone, already records this failure, or its inputs changed since `read`
/// (those new inputs are not tried). The caller still shows the refusal.
/// Returns true when a record was written.
pub fn record_refusal(world: &World, history: &mut History, name: &str, err: &CommandError, read: GenRead) -> bool {
    let record = match read {
        GenRead::Now => RecordGenerationFailure::new(world, name, err),
        GenRead::At(stamp) => RecordGenerationFailure::for_inputs(world, name, err, stamp),
        GenRead::Staged { stamp, entity } => RecordGenerationFailure::for_target(world, name, err, stamp, Some(entity)),
    };
    match record {
        Ok(record) => {
            history.execute(world, record);
            true
        }
        Err(why) => {
            tracing::debug!(op = %name, "no failure record: {why}");
            false
        }
    }
}

impl RecordGenerationFailure {
    /// The operation is still what it was when this record was made: it
    /// exists, and its success stamp and failure record are the ones the
    /// record replaces. A record that lands after a regenerate or an edit
    /// would write an old failure over newer state.
    #[must_use]
    pub fn still_current(&self, world: &World) -> bool {
        model::find_by_name(world, &self.name).is_some_and(|e| {
            e == self.entity
                && model::operation_of(world, &e).is_some_and(|op| op.stamp == self.prev_stamp)
                && operation::failure_of(world, &e) == self.prev
        })
    }
}

impl Command for RecordGenerationFailure {
    fn apply(&self, world: &World) {
        let Some(entity) = model::find_by_name(world, &self.name) else {
            return; // gone underneath us; nothing to record
        };
        entity.entity_view(world).set(self.next.clone());
        set_success_stamp(world, &entity, None);
    }

    fn invert(&self, world: &World) {
        let Some(entity) = model::find_by_name(world, &self.name) else {
            return;
        };
        match &self.prev {
            Some(f) => {
                entity.entity_view(world).set(f.clone());
            }
            // Data components are removed by id (the value form is for tags).
            None => {
                entity.entity_view(world).remove(GenFailure::entity_id(world));
            }
        }
        set_success_stamp(world, &entity, self.prev_stamp);
    }
}
