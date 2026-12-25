//! Operation generation commands: generate one operation, regenerate every stale one.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

use flecs_ecs::prelude::{ComponentId, Entity, World};

use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation;
use crate::schema::{Operation, Toolpath};

/// Generate (or re-generate) an operation: the constructor runs the
/// whole pipeline - region, generator, verification, stamp - so a
/// failure refuses the command instead of half-writing the world, and a
/// success carries its finished output as inert fields.
pub struct GenerateOperation {
    name: String,
    /// #4444 S2: the entity that staged; a re-created operation of the
    /// same name is a different target.
    entity: Entity,
    prev_operation: Operation,
    prev_cache: Option<Toolpath>,
    /// #4480: a success removes the failure record; undo puts it back.
    prev_failure: Option<operation::GenFailure>,
    next_operation: Operation,
    output: Toolpath,
}

/// The constructor split at M5.3 B's seam: [`stage_generation`] does
/// EVERY world read - the entity, the components, the whole job
/// collection, the stamp - and [`Staged::finish`] runs the pure result.
/// One op does stage and finish together, exactly as before; a batch
/// stages all and finishes in parallel, and because a constructor
/// never writes the world, that batch is byte-identical to the serial
/// loop it replaces.
pub(super) struct Staged {
    pub(super) name: String,
    entity: Entity,
    prev_operation: Operation,
    prev_cache: Option<Toolpath>,
    prev_failure: Option<operation::GenFailure>,
    job: operation::GenJob,
    stamp: Option<operation::GenStamp>,
}

/// A generator refusal as the command's error, named for its operation.
/// A refusal that names its spot (#261 part 2; `run_job` already
/// carried it to world) keeps it, so the UI can show where.
fn machining(name: &str, e: &crate::machining2d::GenError) -> CommandError {
    let msg = format!("{name}: {e}");
    // #6442: a refusal that names its field keeps it.
    if let Some(field) = e.field() {
        return CommandError::MachiningField { msg, field };
    }
    // #261 part 3: the moves built before the refusal ride it, display-only.
    if let Some(ghost) = e.ghost() {
        return CommandError::MachiningGhost { msg, at: e.location(), ghost: ghost.clone() };
    }
    match e.location() {
        Some(at) => CommandError::MachiningAt { msg, at },
        None => CommandError::Machining(msg),
    }
}

impl CommandError {
    /// The label of the page field that a refused generation names (#6442), if any.
    #[must_use]
    pub fn field(&self) -> Option<&'static str> {
        match self {
            CommandError::MachiningField { field, .. } => Some(field),
            _ => None,
        }
    }
}

/// #7121: `result` of a job on this thread, or the cancel refusal when a
/// verifier scan of the job was cut short (`camcraft_sim::stop`). Such a
/// job has no complete verdict, so nothing of it is kept.
fn refuse_cut_short<T>(name: &str, result: Result<T, CommandError>) -> Result<T, CommandError> {
    if camcraft_sim::stop::cut_short() {
        return Err(machining(name, &crate::machining2d::GenError::Cancelled));
    }
    result
}

pub(super) fn stage_generation(world: &World, name: &str) -> Result<Staged, CommandError> {
    let Some(entity) = model::find_by_name(world, name) else {
        return Err(CommandError::NotFound(name.to_string()));
    };
    let prev_operation = model::operation_of(world, &entity)
        .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
    // #8206: a setup reference that gives no frame to generate in.
    if let Some(why) = crate::posting::missing_setup_problem(world, name, &entity) {
        return Err(CommandError::Machining(why));
    }
    // #8206: a profile source of a gone setup cuts in the frame of
    // nothing - the generation refuses by name before it stages.
    if let Some(why) = crate::posting::profile_source_problem(world, &prev_operation) {
        return Err(CommandError::Machining(why));
    }
    // M10.1 C: a tool gone or of the wrong family blocks generation by
    // name, before the generator runs - the generators' shape doors stay
    // the backstop behind this one, never the first word.
    if let Some(why) = operation::tool_gate::tool_problem(world, name, &prev_operation) {
        return Err(CommandError::Machining(why));
    }
    let prev_cache = model::toolpath_of(world, &entity);
    let job = operation::collect_job(world, &prev_operation, name).map_err(|e| machining(name, &e))?;
    let stamp = operation::op_stamp(world, &prev_operation, name);
    Ok(Staged {
        name: name.to_string(),
        entity,
        prev_operation,
        prev_cache,
        prev_failure: operation::failure_of(world, &entity),
        job,
        stamp,
    })
}

impl Staged {
    /// #6955: `finish` with `cancel` and `progress` installed on this
    /// thread. A batch round calls it inside each of its parallel tasks,
    /// so each worker thread has its own scopes. Only a result marks the
    /// progress complete.
    pub(super) fn finish_watched(
        self,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        progress: std::sync::Arc<camcraft_motion::progress::Progress>,
    ) -> Result<GenerateOperation, CommandError> {
        let _sink = camcraft_motion::progress::Scope::install(std::sync::Arc::clone(&progress));
        let result = self.finish_cancellable(cancel);
        if result.is_ok() {
            progress.complete();
        }
        result
    }

    /// #3035: `finish` with `cancel` as this thread's cancel flag. #7121:
    /// the verifier reads the same flag in its plane scan. A scan that the
    /// flag cut short is not a verdict, so its job is refused as cancelled
    /// here, whatever it built.
    fn finish_cancellable(self, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Result<GenerateOperation, CommandError> {
        let _flag = camcraft_motion::cancel::Scope::install(std::sync::Arc::clone(&cancel));
        let _stop = camcraft_sim::stop::Scope::install(cancel);
        let name = self.name.clone();
        refuse_cut_short(&name, self.finish())
    }

    pub(super) fn finish(self) -> Result<GenerateOperation, CommandError> {
        let (path, warnings) = operation::run_job(self.job).map_err(|e| machining(&self.name, &e))?;
        let stamp = self.stamp.ok_or_else(|| {
            CommandError::Machining(format!(
                "{}: its tool or geometry source vanished mid-generation",
                self.name
            ))
        })?;
        let next_operation = Operation {
            stamp: Some(stamp),
            ..self.prev_operation.clone()
        };
        Ok(GenerateOperation {
            name: self.name,
            entity: self.entity,
            prev_operation: self.prev_operation,
            prev_cache: self.prev_cache,
            prev_failure: self.prev_failure,
            next_operation,
            output: Toolpath::new(path, warnings),
        })
    }
}

impl GenerateOperation {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        stage_generation(world, name)?.finish()
    }

    /// The operation this command generates.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// #2257: the operation and its cached path are still what they were
    /// when the generation was staged. A background generation that lands
    /// after an edit, an undo or a delete of its operation is discarded:
    /// applying it would write old parameters over the user's newer ones.
    /// #4480: the failure record too - a refusal that was undone, then
    /// redone while the run was out, would otherwise be lost to the undo
    /// of this success (it restores the record as it was at staging).
    /// #4444 S2: also the same entity (a deleted and re-created operation
    /// of the same name is a new target), and the same inputs stamp (a tool,
    /// stock, geometry or predecessor edit that leaves the operation record
    /// as it was still makes the result stale). The stamp runs last: it is
    /// the one check that reads more than this operation.
    #[must_use]
    pub fn still_current(&self, world: &World) -> bool {
        model::find_by_name(world, &self.name).is_some_and(|e| {
            e == self.entity
                && model::operation_of(world, &e).is_some_and(|op| {
                    op == self.prev_operation
                        && model::toolpath_of(world, &e) == self.prev_cache
                        && operation::failure_of(world, &e) == self.prev_failure
                        && operation::op_stamp(world, &op, &self.name) == self.next_operation.stamp
                })
        })
    }
}

/// #2257: one generation split at the M5.3 B seam for a background
/// worker. [`StagedGeneration::new`] does every world read on the caller's
/// thread; [`StagedGeneration::finish`] reads no world and can run on any
/// thread. `GenerateOperation::new` is exactly `new` then `finish`.
pub struct StagedGeneration(Staged);

impl StagedGeneration {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        stage_generation(world, name).map(Self)
    }

    /// The operation this generation is for.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// The stamp of the inputs this generation read, when it staged. A
    /// failure of the run is a record about these inputs (#4480).
    #[must_use]
    pub fn inputs_stamp(&self) -> Option<operation::GenStamp> {
        self.0.stamp
    }

    /// #4444 S2: what this run read, for the record of its refusal: the
    /// inputs stamp and the entity that staged.
    #[must_use]
    pub fn read(&self) -> super::GenRead {
        super::GenRead::Staged { stamp: self.0.stamp, entity: self.0.entity }
    }

    /// Run the generator, verification and stamp on the staged job.
    pub fn finish(self) -> Result<GenerateOperation, CommandError> {
        self.0.finish()
    }

    /// #3035: [`finish`](Self::finish) with `cancel` as this thread's
    /// cancel flag. When the flag is set, the job stops at its next cancel
    /// point and refuses with no path.
    pub fn finish_cancellable(self, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Result<GenerateOperation, CommandError> {
        self.0.finish_cancellable(cancel)
    }

    /// #4444: [`finish_cancellable`](Self::finish_cancellable) that also
    /// counts its steps into `progress`, which another thread reads live.
    /// Only a result marks the progress complete: a refusal or a cancel
    /// leaves it below 100 %.
    pub fn finish_watched(
        self,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        progress: std::sync::Arc<camcraft_motion::progress::Progress>,
    ) -> Result<GenerateOperation, CommandError> {
        let _sink = camcraft_motion::progress::Scope::install(std::sync::Arc::clone(&progress));
        let result = self.finish_cancellable(cancel);
        if result.is_ok() {
            progress.complete();
        }
        result
    }
}

impl Command for GenerateOperation {
    fn apply(&self, world: &World) {
        let Some(entity) = model::find_by_name(world, &self.name) else {
            return; // the tree deleted it underneath us; nothing to write
        };
        entity.entity_view(world).set(self.next_operation.clone());
        entity
            .entity_view(world)
            .set(self.output.clone());
        entity.entity_view(world).remove(operation::GenFailure::entity_id(world));
    }

    fn invert(&self, world: &World) {
        let Some(entity) = model::find_by_name(world, &self.name) else {
            return;
        };
        entity.entity_view(world).set(self.prev_operation.clone());
        match &self.prev_failure {
            Some(f) => {
                entity.entity_view(world).set(f.clone());
            }
            None => {
                entity.entity_view(world).remove(operation::GenFailure::entity_id(world));
            }
        }
        match &self.prev_cache {
            Some(cache) => {
                entity.entity_view(world).set(cache.clone());
            }
            None => {
                // No cache existed before: remove the component by its id
                // (flecs removals are id-based for data components; the
                // value form only works for tags).
                entity
                    .entity_view(world)
                    .remove(Toolpath::entity_id(world));
            }
        }
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use crate::machining2d::GenError;

    /// #6442: a refusal that names its field keeps it in the command's
    /// error, and still reads as every other generation refusal.
    #[test]
    fn a_field_refusal_keeps_its_field_in_the_command_error() {
        let e = machining("Chamfer1", &GenError::invalid_field("the side is undecided", "Side"));
        assert_eq!(e.field(), Some("Side"));
        assert_eq!(e.to_string(), "could not generate the toolpath: Chamfer1: invalid machining parameters: the side is undecided");
        let plain = machining("Chamfer1", &GenError::Invalid("x".into()));
        assert_eq!(plain.field(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #7121: a job whose verifier scan was cut short is refused as
    /// cancelled, also when the job itself gave a result. A job that no
    /// stop cut short keeps its result, with the flag set or clear.
    #[test]
    fn a_job_whose_scan_was_cut_short_is_refused_as_cancelled() {
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let _stop = camcraft_sim::stop::Scope::install(flag);
        assert!(refuse_cut_short("Op", Ok(7)).is_ok_and(|v| v == 7), "no scan read the flag");
        assert!(camcraft_sim::stop::requested(), "a scan reads the flag and ends early");
        match refuse_cut_short("Op", Ok(7)) {
            Err(CommandError::Machining(msg)) => assert_eq!(msg, "Op: generation cancelled before it finished"),
            other => panic!("a result of a scan that was cut short: {other:?}"),
        }
    }
}
