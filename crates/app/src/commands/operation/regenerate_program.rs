//! Rebuild a whole program as one command, following CamCraft's staged generation and history model (#6827).

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError, GenerateOperation, RecordGenerationFailure, StagedGeneration};
use crate::schema::Operation;
use crate::{model, operation, setup};

/// All successful paths and recordable failures form a single history entry.
#[derive(Default)]
pub struct RegenerateProgram {
    paths: Vec<GenerateOperation>,
    failures: Vec<RecordGenerationFailure>,
    refusals: Vec<(String, String)>,
}

impl RegenerateProgram {
    /// Synchronous equivalent of the ribbon's background rounds.
    #[must_use]
    pub fn new(world: &World) -> Self {
        let mut batch = ProgramBatch::new(world);
        while let Some(round) = batch.next_round(world) {
            batch.land(world, round.finish());
        }
        batch.finish()
    }

    pub fn regenerated(&self) -> usize {
        self.paths.len()
    }

    /// #6837: the operations that got a new path, in program order.
    pub fn regenerated_names(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(GenerateOperation::name)
    }

    pub fn refusals(&self) -> &[(String, String)] {
        &self.refusals
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.failures.is_empty()
    }
}

impl Command for RegenerateProgram {
    fn apply(&self, world: &World) {
        for path in &self.paths {
            path.apply(world);
        }
        for failure in &self.failures {
            failure.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for failure in self.failures.iter().rev() {
            failure.invert(world);
        }
        for path in self.paths.iter().rev() {
            path.invert(world);
        }
    }
}

/// Consume the program once, irrespective of freshness. Stage one operation
/// per round so even a setup that inherits material from another setup
/// sees every earlier result. No intermediate result survives cancellation.
pub struct ProgramBatch {
    remaining: std::vec::IntoIter<String>,
    command: RegenerateProgram,
    /// Every landed round in landing order, with what it read.
    landed: Vec<Landed>,
}

/// What a round read when it was staged: the operation as it was, the
/// failure record on it and the stamp of its inputs. `None` for the
/// operation means that no such operation existed. #6997: also the entity
/// that it read (#4444 S2): a deleted and restored operation of the same
/// name is a different target, so a refusal for the old one is stale.
#[derive(Clone, PartialEq)]
struct Seen {
    entity: Option<Entity>,
    operation: Option<Operation>,
    failure: Option<operation::GenFailure>,
    inputs: Option<operation::GenStamp>,
}

fn seen(world: &World, name: &str, inputs: Option<operation::GenStamp>) -> Seen {
    let entity = model::find_by_name(world, name).filter(|e| model::is_operation(world, e));
    Seen {
        entity,
        operation: entity.as_ref().and_then(|e| model::operation_of(world, e)),
        failure: entity.as_ref().and_then(|e| operation::failure_of(world, e)),
        inputs,
    }
}

/// What a landed round put in the command.
enum Landing {
    /// Index into the command's paths.
    Path(usize),
    /// Index into the command's failure records.
    Failure(usize),
    /// A refusal that has no record (an unknown or incomplete operation).
    Refused,
}

struct Landed {
    name: String,
    seen: Seen,
    landing: Landing,
}

pub struct ProgramRound {
    name: String,
    seen: Seen,
    staged: Result<StagedGeneration, CommandError>,
}

pub struct FinishedProgramRound {
    name: String,
    seen: Seen,
    result: Result<GenerateOperation, CommandError>,
}

impl ProgramRound {
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str())
    }

    #[must_use]
    pub fn finish(self) -> FinishedProgramRound {
        FinishedProgramRound {
            name: self.name,
            seen: self.seen,
            result: self.staged.and_then(StagedGeneration::finish),
        }
    }

    /// #6837: [`finish`](Self::finish) that stops at the generator's next
    /// cancel point once `stop` is set (the MCP background lane).
    #[must_use]
    pub fn finish_cancellable(self, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> FinishedProgramRound {
        FinishedProgramRound {
            name: self.name,
            seen: self.seen,
            result: self.staged.and_then(|job| job.finish_cancellable(stop)),
        }
    }

    /// The name of the operation this round generates.
    pub fn name(&self) -> &str {
        &self.name
    }
}

fn inputs(world: &World, name: &str) -> Option<operation::GenStamp> {
    let entity = model::find_by_name(world, name)?;
    let op = model::operation_of(world, &entity)?;
    operation::op_stamp(world, &op, name)
}

impl ProgramBatch {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let names: Vec<_> = setup::operation_order(world).into_iter().map(|(name, _)| name).collect();
        Self { remaining: names.into_iter(), command: RegenerateProgram::default(), landed: Vec::new() }
    }

    pub fn next_round(&mut self, world: &World) -> Option<ProgramRound> {
        let name = self.remaining.next()?;
        self.command.apply(world);
        let staged = StagedGeneration::new(world, &name);
        let inputs = match &staged {
            Ok(job) => job.inputs_stamp(),
            Err(_) => inputs(world, &name),
        };
        let seen = seen(world, &name, inputs);
        self.command.invert(world);
        Some(ProgramRound { name, seen, staged })
    }

    /// Check the same world the round read: the operation exists, and each
    /// landed round and `round` still read what they read when they were
    /// staged. Every landed round is checked in landing order, before its
    /// own result is applied, so the check never trusts a world it has not
    /// verified. Only the verified prefix is applied for the check, and it
    /// is inverted on every exit: the world is the same after the call.
    /// The caller also discards a batch if the document changed between rounds.
    #[must_use]
    pub fn still_current(&self, world: &World, round: &FinishedProgramRound) -> bool {
        let mut applied = 0;
        let mut current = true;
        for step in &self.landed {
            if !self.landed_current(world, step) {
                current = false;
                break;
            }
            self.apply_landed(world, step);
            applied += 1;
        }
        if current {
            current = Self::exists(world, &round.name)
                && seen(world, &round.name, inputs(world, &round.name)) == round.seen
                && round.result.as_ref().map_or(true, |p| p.still_current(world));
        }
        for step in self.landed[..applied].iter().rev() {
            self.invert_landed(world, step);
        }
        current
    }

    fn exists(world: &World, name: &str) -> bool {
        model::find_by_name(world, name).is_some_and(|e| model::is_operation(world, &e))
    }

    fn landed_current(&self, world: &World, step: &Landed) -> bool {
        Self::exists(world, &step.name)
            && seen(world, &step.name, inputs(world, &step.name)) == step.seen
            && match step.landing {
                Landing::Path(i) => self.command.paths[i].still_current(world),
                Landing::Failure(i) => self.command.failures[i].still_current(world),
                Landing::Refused => true,
            }
    }

    fn apply_landed(&self, world: &World, step: &Landed) {
        match step.landing {
            Landing::Path(i) => self.command.paths[i].apply(world),
            Landing::Failure(i) => self.command.failures[i].apply(world),
            Landing::Refused => {}
        }
    }

    fn invert_landed(&self, world: &World, step: &Landed) {
        match step.landing {
            Landing::Path(i) => self.command.paths[i].invert(world),
            Landing::Failure(i) => self.command.failures[i].invert(world),
            Landing::Refused => {}
        }
    }

    pub fn land(&mut self, world: &World, round: FinishedProgramRound) {
        let FinishedProgramRound { name, seen, result } = round;
        let landing = match result {
            Ok(path) => {
                self.command.paths.push(path);
                Landing::Path(self.command.paths.len() - 1)
            }
            Err(err) => {
                // Invalidate a previously clean result. Keep the text even for
                // incomplete inputs and failures already recorded in the world.
                self.command.apply(world);
                let record = RecordGenerationFailure::for_inputs(world, &name, &err, seen.inputs);
                self.command.invert(world);
                self.command.refusals.push((name.clone(), err.to_string()));
                match record {
                    Ok(record) => {
                        self.command.failures.push(record);
                        Landing::Failure(self.command.failures.len() - 1)
                    }
                    Err(_) => Landing::Refused,
                }
            }
        };
        self.landed.push(Landed { name, seen, landing });
    }

    #[must_use]
    pub fn finish(self) -> RegenerateProgram {
        self.command
    }
}
