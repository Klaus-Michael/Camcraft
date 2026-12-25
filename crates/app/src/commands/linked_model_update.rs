//! Linked-model re-import planning (#5127): one parsed import becomes one
//! validated UpdateModel for every model linked to the same file, wrapped
//! as one history entry. Provenance: CamCraft's own command batching rules.

use std::path::Path;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use crate::commands::{BatchCommand, Command, CommandError, ImportModel, UpdateModel};
use crate::schema::ModelSource;

/// A fully validated one-step update of every model linked to one file.
pub struct LinkedModelUpdate {
    names: Vec<String>,
    summaries: Vec<String>,
    picks: Vec<(String, Value)>,
    batch: BatchCommand,
}

impl LinkedModelUpdate {
    /// Construct every update before any one of them reaches history.
    pub fn new(
        world: &World,
        import: &ImportModel,
        path: &Path,
        project: Option<&Path>,
    ) -> Result<Option<Self>, CommandError> {
        let Some(source) = import.source() else {
            return Ok(None);
        };
        let links = crate::model_source::linked_models_at(
            world,
            Path::new(&source.path),
            project,
        )
        .map_err(|error| {
            CommandError::Invalid(format!(
                "cannot resolve linked model path {}: {error}",
                source.path
            ))
        })?;
        if links.is_empty() {
            return Ok(None);
        }
        let digest = source.sha256.clone();
        let mut names = Vec::with_capacity(links.len());
        let mut summaries = Vec::with_capacity(links.len());
        let mut picks = Vec::new();
        let mut updates: Vec<UpdateModel> = Vec::with_capacity(links.len());
        for (name, link) in links {
            let source = ModelSource {
                path: link.path,
                sha256: digest.clone(),
                // #3691: the folder the link text is read against stays.
                base: link.base,
            };
            let update = match update(world, &name, import, source) {
                Ok(update) => update,
                Err(error) => {
                    for staged in updates.iter().rev() {
                        staged.invert(world);
                    }
                    return Err(error);
                }
            };
            summaries.push(update.summary());
            if let Some(report) = update.follow_report().to_json() {
                picks.push((name.clone(), report));
            }
            names.push(name);
            // A later command must snapshot this command's operation changes:
            // one operation can pick faces on several linked models.
            update.apply(world);
            updates.push(update);
        }
        // Keep the constructed commands; remove every temporary write before
        // this planner returns, with no history entry and no visible state.
        for staged in updates.iter().rev() {
            staged.invert(world);
        }
        let commands = updates
            .into_iter()
            .map(|update| Box::new(update) as Box<dyn Command>)
            .collect();
        Ok(Some(Self {
            names,
            summaries,
            picks,
            batch: BatchCommand::new(
                format!("Update linked models from {}", path.display()),
                commands,
            ),
        }))
    }

    /// The updated model names, in document name order.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// A single-target summary or every target and its summary.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.names.len() == 1 {
            return self.summaries[0].clone();
        }
        self.names
            .iter()
            .zip(&self.summaries)
            .map(|(name, summary)| format!("{name} ({summary})"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Follow reports, preserving the old one-target shape.
    #[must_use]
    pub fn picks(&self) -> Option<Value> {
        if self.names.len() == 1 {
            return self.picks.first().map(|(_, report)| report.clone());
        }
        if self.picks.is_empty() {
            return None;
        }
        Some(json!({
            "models": self
                .picks
                .iter()
                .map(|(name, report)| json!({ "model": name, "picks": report }))
                .collect::<Vec<_>>(),
        }))
    }

    /// Execute this plan as one history entry.
    #[must_use]
    pub fn into_command(self) -> BatchCommand {
        self.batch
    }
}

fn update(
    world: &World,
    name: &str,
    import: &ImportModel,
    source: ModelSource,
) -> Result<UpdateModel, CommandError> {
    Ok(UpdateModel::new(world, name, import.mesh().clone())?
        .with_fidelity(import.coarse_mm())
        .with_file_tolerance(import.file_tolerance())
        .with_coarse_cause(import.coarse_cause())
        .with_hole(import.hole().map(str::to_string))
        .with_budget(import.facet_budget())
        .with_step_source(import.step_source().map(str::to_string))
        .with_source(Some(source))
        .with_source_faces(import.source_faces())
        .with_brep_faces(import.brep_faces())
        .with_threads(import.threads()))
}
