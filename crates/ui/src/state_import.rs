//! Landing a completed model import on the UI thread (#5127).
//! Provenance: CamCraft's own import, command and UI status laws.

use camcraft_app::commands::{CommandError, ImportFixture, ImportModel, UpdateModel};
use camcraft_app::model;
use camcraft_app::schema::ModelSource;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{ErrorScope, State, timed_import_status};

impl State {
    /// Called on this thread when a worker result arrives (or inline
    /// fallback completes). Execution stays a normal history command.
    pub(super) fn finish_import(&mut self, result: Result<ImportModel, CommandError>) {
        self.finish_import_inner(result);
        // #3659: the next unit question comes after this import has landed.
        self.promote_step_units_question();
    }

    fn finish_import_inner(&mut self, result: Result<ImportModel, CommandError>) {
        // #662: the file a landed import came from joins the recent models.
        let file = self.import.file.take();
        // #6721: the link check's own import, and the ops Stale before it.
        let link = self.link_import_landing(file.as_deref());
        let secs = self
            .import.started
            .take()
            .map_or(0.0, |time| time.elapsed().as_secs_f64());
        match result {
            Ok(mut command) => {
                // #5955: a landed import ends the row of an earlier failure.
                self.import.failure = None;
                self.clear_reason("Open");
                self.clear_reason("Drop");
                let changed = if command.notes().is_empty() {
                    String::new()
                } else {
                    format!(" - {}", command.notes().join("; "))
                };
                if let Some(binding) = self.import_as_fixture.take() {
                    let target = match file.as_deref() {
                        Some(path) => fixture_link_target(
                            &self.world,
                            path,
                            self.project_path.as_deref(),
                        ),
                        None => Ok(None),
                    };
                    match target {
                        Ok(Some((linked, link))) => {
                            if linked != command.name() {
                                command = command.renamed(&linked);
                            }
                            if let Some(mut source) = command.source().cloned() {
                                // #3691: the folder the text is read against rides too.
                                source.path = link.path;
                                source.base = link.base;
                                command = command.with_source(Some(source));
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            self.refuse(
                                ErrorScope::Setup,
                                format!("fixture not imported: {error}"),
                            );
                            return;
                        }
                    }
                    self.finish_fixture_import(command, binding, file.as_deref(), secs, &changed);
                    return;
                }
                if let Some(path) = file.as_deref() {
                    match self.finish_linked_import(&command, path, secs, &changed) {
                        Ok(true) => {
                            if let Some(link) = link {
                                self.link_update_landed(link);
                            }
                            return;
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.import_failed(Some(path), error.to_string());
                            return;
                        }
                    }

                }
                self.finish_single_import(command, file.as_deref(), secs, &changed);
            }
            Err(CommandError::Import(camcraft_app::geometry::ImportError::StepUnitsMissing))
                if file.is_some() =>
            {
                let as_fixture = self.import_as_fixture.take();
                if let Some(path) = file {
                    self.ask_step_units(path, as_fixture);
                }
            }

            Err(error) => {
                self.import_as_fixture = None;
                self.import_failed(file.as_deref(), error.to_string());
            }
        }

    }

    /// #5955: the file's name as the user picked it, its extension kept.
    pub(super) fn file_name(path: &std::path::Path) -> String {
        path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// #5955: a failed import says so on the status, in the Issues card
    /// and in the kit's notice; the document is unchanged.
    fn import_failed(&mut self, file: Option<&std::path::Path>, reason: String) {
        // The reason is the row of the Issues card (#5955); the bar says the word.
        *self.status = crate::status_reasons::word_line("import refused");
        let file = file.map_or_else(|| "The model".to_owned(), Self::file_name);
        self.import.failure = Some(crate::egui_app::import_failure::ImportFailure::new(file, reason));
    }

    /// #5955: the last failed import, `Some` until an import lands or the
    /// document is switched. Its row stands in the Issues card. #6166: the
    /// field lives in the import state now; this is its read path.
    pub fn import_failure(&self) -> &Option<crate::egui_app::import_failure::ImportFailure> {
        &self.import.failure
    }

    /// The write path of the last failed import (#6166: it lives in the
    /// import state now).
    pub fn import_failure_mut(&mut self) -> &mut Option<crate::egui_app::import_failure::ImportFailure> {
        &mut self.import.failure
    }

    /// #5955: Cancel of the import progress. The running import and the
    /// queued ones are dropped and the worker is told to stop: a STEP or
    /// Solidcraft read stops at the kernel's next cancellation point, any
    /// other read runs to its end. Its result has no receiver, so nothing
    /// lands in the document and no history entry is written. Until the
    /// worker has stopped, a new import waits (one worker at most).
    pub(crate) fn cancel_import(&mut self) {
        let running = self.import.rx.take().is_some();
        let queued = self.import.queue.len();
        self.import.queue.clear();
        self.stop_import_worker();
        let file = self.import.file.take();
        self.import.started = None;
        self.import_as_fixture = None;
        self.forget_link_import();
        // A unit chosen for a dropped file is not kept for a later import.
        self.step_units_next = None;
        if !running && queued == 0 {
            return;
        }
        let name = file.as_deref().map_or_else(|| "the model".to_owned(), Self::file_name);
        *self.status = format!("import of {name} cancelled - the document is unchanged");
        diag_info!("import: cancelled ({name}, {queued} queued dropped)");
        // The questions that waited behind this import are not lost.
        self.promote_step_units_question();
    }

    /// #5955: tell the running worker to stop; it drains until it ends.
    pub(super) fn stop_import_worker(&mut self) {
        if let Some(worker) = self.import.stop.take() {
            worker.stop.store(true, Ordering::Release);
            self.import.draining = Some(worker.ended);
        }
    }

    /// #5955: a cancelled worker has not stopped yet.
    pub(super) fn import_draining(&self) -> bool {
        self.import.draining.as_ref().is_some_and(|ended| !ended.load(Ordering::Acquire))
    }

    /// The import row of the progress card: the running import, or the
    /// next queued one while a cancelled worker stops. `None` otherwise.
    pub(crate) fn import_progress(&self) -> Option<ImportRow> {
        if self.import.rx.is_some() {
            let file = self.import.file.as_deref().map_or_else(|| "model".to_owned(), Self::file_name);
            let secs = self.import.started.map_or(0.0, |t| t.elapsed().as_secs_f64());
            return Some(ImportRow { file, secs, waiting: false });
        }
        let next = self.import.queue.front().filter(|_| self.import_draining())?;
        Some(ImportRow { file: Self::file_name(next), secs: 0.0, waiting: true })
    }

    /// Tests: an import whose result comes through `rx`, which the test
    /// holds, so no frame races a real importer. Returns the worker's stop
    /// and "ended" flags, which the test plays.
    #[cfg(test)]
    pub(crate) fn import_with_for_test(
        &mut self,
        path: std::path::PathBuf,
        rx: std::sync::mpsc::Receiver<Result<ImportModel, CommandError>>,
    ) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        self.import.file = Some(path);
        self.import.started = Some(camcraft_app::clock::Instant::now());
        self.import.rx = Some(rx);
        let worker = ImportWorker::new();
        let flags = (worker.stop.clone(), worker.ended.clone());
        self.import.stop = Some(worker);
        flags
    }

    fn finish_fixture_import(
        &mut self,
        command: ImportModel,
        binding: Option<String>,
        file: Option<&std::path::Path>,
        secs: f64,
        changed: &str,
    ) {
        let name = command.name().to_string();
        match ImportFixture::new(&self.world, command, binding.as_deref()) {
            Ok(command) => {
                let verb = match command.update_summary() {
                    Some(summary) => timed_import_status(
                        secs,
                        &format!("updated {name}"),
                        &format!(" ({summary})"),
                    ),
                    None => timed_import_status(secs, &format!("imported {name}"), ""),
                };
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.note_recent_model(file);
                *self.status = match binding {
                    Some(setup) => {
                        format!("{verb}; marked as {setup}'s fixture{changed}")
                    }
                    None => format!("{verb}; marked as a fixture{changed}"),
                };
            }
            Err(error) => {
                self.refuse(ErrorScope::Setup, format!("fixture not imported: {error}"));
            }
        }
    }

    fn finish_single_import(
        &mut self,
        command: ImportModel,
        file: Option<&std::path::Path>,
        secs: f64,
        changed: &str,
    ) {
        let name = command.name().to_string();
        if model::find_by_name(&self.world, &name).is_some() {
            let (coarse, budget, hole) =
                (command.coarse_mm(), command.facet_budget(), command.hole().map(str::to_string));
            match UpdateModel::new(&self.world, &name, command.mesh().clone()).map(|update| {
                update
                    .with_fidelity(coarse)
                    .with_file_tolerance(command.file_tolerance())
                    .with_coarse_cause(command.coarse_cause())
                    .with_hole(hole)
                    .with_budget(budget)
                    .with_step_source(command.step_source().map(str::to_string))
                    .with_source(command.source().cloned())
                    .with_source_faces(command.source_faces())
                    .with_brep_faces(command.brep_faces())
                    .with_threads(command.threads())
            }) {
                Ok(update) => {
                    let summary = update.summary();
                    self.history.execute(&self.world, update);
                    self.doc_version += 1;
                    self.note_recent_model(file);
                    *self.status = format!(
                        "{}{changed}",
                        timed_import_status(
                            secs,
                            &format!("updated {name}"),
                            &format!(" ({summary})"),
                        )
                    );
                }
                Err(error) => self.import_failed(file, error.to_string()),
            }
        } else if !model::name_is_free(&self.world, &name) {
            // A model group keeps its name: the import is refused by name.
            self.import_failed(file, format!("'{name}' is reserved by a model group"));
            return;
        } else {
            // #6662: the first model of a project is framed, as an opened
            // project is (#1997): the empty project's view shows the
            // origin, and a part far from it drew nothing there. A later
            // model leaves the camera where the user has it.
            let first = model::model_entities(&self.world).is_empty();
            self.history.execute(&self.world, command);
            self.doc_version += 1;
            self.note_recent_model(file);
            if first {
                self.frame_all();
            }
            *self.status = format!(
                "{}{changed}",
                timed_import_status(secs, &format!("imported {name}"), "")
            );
        }
        if let Some((entity, chord)) = model::find_by_name(&self.world, &name).and_then(|entity| {
            camcraft_app::model_fidelity::chord_of(&self.world, &entity)
                .map(|chord| (entity, chord))
        }) {
            let said = camcraft_app::mesh_open::summary(&self.world, &entity, chord);
            *self.status = format!("{} - {said}", self.status);
        }
    }
}

fn fixture_link_target(
    world: &flecs_ecs::prelude::World,
    path: &std::path::Path,
    project: Option<&std::path::Path>,
) -> Result<Option<(String, ModelSource)>, String> {
    let mut links = camcraft_app::model_source::linked_models_at(world, path, project)
        .map_err(|error| format!("cannot resolve {}: {error}", path.display()))?;
    let fixtures: Vec<_> = links
        .iter()
        .filter(|(name, _)| {
            model::find_by_name(world, name)
                .is_some_and(|entity| model::is_fixture(world, &entity))
        })
        .cloned()
        .collect();
    match fixtures.as_slice() {
        [fixture] => Ok(Some(fixture.clone())),
        [] if links.len() == 1 => Ok(links.pop()),
        [] if links.is_empty() => Ok(None),
        _ => {
            let names = links
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!(
                "the imported file is linked to several models ({names}); select one unambiguous fixture"
            ))
        }
    }
}

/// #5955: the running import worker's flags: `stop` (Cancel sets it; the
/// kernel read stops at its next point) and `ended` (the worker sets it
/// when it ends, however it ends).
pub(super) struct ImportWorker {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) ended: Arc<AtomicBool>,
}

impl ImportWorker {
    pub(super) fn new() -> Self {
        Self { stop: Arc::new(AtomicBool::new(false)), ended: Arc::new(AtomicBool::new(false)) }
    }

    /// Sets `ended` when the returned guard drops: at the worker's end.
    pub(super) fn ended_on_drop(ended: Arc<AtomicBool>) -> impl Drop {
        struct Ended(Arc<AtomicBool>);
        impl Drop for Ended {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        Ended(ended)
    }
}

/// #5955: the import row of the progress card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImportRow {
    /// The file's name, its extension kept.
    pub(crate) file: String,
    /// Seconds since the import started.
    pub(crate) secs: f64,
    /// A cancelled worker still stops; this import waits for it.
    pub(crate) waiting: bool,
}
