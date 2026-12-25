//! Running an import: the worker thread, its poll, the queue and the
//! reset when the document is replaced (#5127, #5955; part 1 of #6166).
//! Provenance: CamCraft's own import and command laws.

use std::path::PathBuf;
use std::sync::mpsc::{self, TryRecvError};

use camcraft_app::clock::Instant;
use camcraft_app::commands::ImportModel;

use super::import_ui::ImportWorker;
use super::{State, file_label};

impl State {
    pub(super) fn import_path(&mut self, path: PathBuf) {
        // Parsing happens at command construction, like everything else -
        // it just happens to be off-thread now, so a heavy STEP tessellates
        // while the window keeps painting.
        // #5955: one import worker at most - a cancelled one that has not
        // stopped yet keeps the next import waiting.
        if self.import.rx.is_some() || self.import_draining() {
            *self.status = format!("queued {} for import", file_label(&path));
            self.import.queue.push_back(path);
            return;
        }
        self.begin_import(path);
    }

    pub(super) fn begin_import(&mut self, path: PathBuf) {
        *self.status = format!("importing {}…", file_label(&path));
        self.import.file = Some(path.clone());
        self.import.started = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        let worker_path = path.clone();
        let budget = self.step_budget_for(&path);
        // #1874: the unit chosen for a STEP file that states none.
        let units = self.take_step_units(&path);
        if let (Some(b), false) = (budget, self.step_budget.explicit) {
            *self.status = format!("importing {} under its recorded STEP facet budget of {b}…", file_label(&path));
        }
        let worker = ImportWorker::new();
        let (stop, ended) = (worker.stop.clone(), worker.ended.clone());
        let spawned = std::thread::Builder::new()
            .name("camcraft-import".to_string())
            .spawn(move || {
                // #5955: the flag says the worker ended, however it ends.
                let _ended = ImportWorker::ended_on_drop(ended);
                // No World here: pure file + geometry work, Send across.
                // Cancel stops a STEP read at the kernel's next point.
                let result = ImportModel::within_in_stoppable(&worker_path, budget, units, stop);
                // A dropped rx means the document changed or we are closing;
                // the command is simply never applied.
                if tx.send(result).is_err() {
                    diag_warn!("import: result discarded, no receiver");
                }
            });
        match spawned {
            Ok(_) => {
                self.import.rx = Some(rx);
                self.import.stop = Some(worker);
            }
            Err(err) => {
                // Thread exhaustion must not lose the import: run inline.
                diag_warn!("import: worker spawn failed ({err}); running inline");
                let result = ImportModel::within_in(&path, budget, units);
                self.finish_import(result);
            }
        }
    }

    /// Non-blocking worker check; call once per frame. Also starts the next
    /// queued import when the worker is free.
    pub(super) fn poll_import(&mut self) {
        // take() first so no borrow of self straddles the mutation arms.
        let outcome = match &self.import.rx {
            Some(rx) => match rx.try_recv() {
                Ok(result) => Some(Ok(result)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        match outcome {
            Some(Ok(result)) => {
                self.import.rx = None;
                self.import.stop = None;
                self.finish_import(result);
            }
            Some(Err(())) => {
                // Thread died without sending (a panic in the parser): the
                // Prime Directive says surface it, never hang waiting.
                self.import.rx = None;
                self.import.stop = None;
                // #6721: a link import that never lands is not the next one.
                self.forget_link_import();
                let file = self.import.file.take().map_or_else(|| "The model".to_owned(), |p| Self::file_name(&p));
                self.import.started = None;
                *self.status = crate::status_reasons::word_line("import failed");
                // #5955: the failure is told in the Issues card and a notice.
                self.import.failure = Some(crate::egui_app::import_failure::ImportFailure::new(
                    file,
                    "the import worker stopped without a result".to_owned(),
                ));
                diag_warn!("import: worker thread exited without a result");
                // The questions that waited behind this import are not lost.
                self.promote_step_units_question();
            }
            None => {}
        }
        // Still running: keep the elapsed readout honest in the status bar.
        if self.import.rx.is_some()
            && let Some(t0) = self.import.started
        {
            let secs = t0.elapsed().as_secs_f64();
            if secs >= 1.0 {
                let label = self
                    .import.file
                    .as_deref()
                    .map_or_else(|| "model".to_string(), file_label);
                *self.status = format!("importing {label}… {secs:.0}s");
            }
        }
        if self.import.rx.is_none()
            && !self.import_draining()
            && let Some(next) = self.import.queue.pop_front()
        {
            self.begin_import(next);
        }
    }

    /// #7432: the worker polls of `drain_actions` alone (import, then
    /// generation), for a window that draws no frame (`hidden_poll::wake`).
    pub(crate) fn poll_workers(&mut self) {
        self.poll_import();
        self.poll_generation();
    }

    /// The shell polls a running import on a timer while otherwise idle.
    pub(crate) fn import_in_progress(&self) -> bool {
        self.import.rx.is_some() || !self.import.queue.is_empty()
    }

    /// Drop any live/queued imports because the document is being replaced.
    /// A worker still running finishes in the background and discards itself.
    pub(super) fn abandon_imports(&mut self) {
        // #2257: a generation of the old document never lands in the new;
        // #5504: nor do its job ends.
        self.gen_jobs.replace_document();
        // #7054: nor is a post of the old document written.
        self.post_jobs.stop();
        if self.import.rx.take().is_some() {
            diag_warn!("import: document changed; pending import discarded");
        }
        // #5955: the worker of the old document's import is told to stop.
        self.stop_import_worker();
        self.import.queue.clear();
        self.import.file = None;
        self.import.started = None;
        self.import_as_fixture = None;
        self.forget_link_import();
        // #5955: a failed import of the old document is not the new one's.
        self.import.failure = None;
        self.step_units_ask = None;
        self.step_units_waiting.clear();
        self.step_units_next = None;
    }
}
