//! #7054 S4: the Post dialog's hold runs on the post job, after each
//! settled edit. The frame never runs a post: a changed document or dialog
//! input asks here, waits `DEBOUNCE` with no newer change, stages a copy
//! with its key (the same frame), and a worker runs `post_hold` on it. The
//! answer is kept only if the document stamp and the Checks key are still
//! the ones of the copy; any other answer is dropped. Until an answer, the
//! verdict is `Checking`, which is never a pass. A dialog that opens starts
//! with no answer: the text of the user's post file is in no key. What the job cannot take
//! (background off, an Agie job, a document that does not copy) holds in
//! the window, as before. A press of Post, a new document and Quit drop
//! the hold (`PostJobs::stop`); its worker ends at its next stop point.
//! Provenance: our own code over std's threads and mpsc, the pattern of
//! `post_job`; no HSMWorks material.

use std::sync::{Arc, mpsc::{self, Receiver, TryRecvError}};
use std::thread::JoinHandle;
use std::time::Duration;

use camcraft_app::clock::Instant;
use camcraft_app::document_copy::Staged;
use camcraft_app::jobs::BeforeRun;
use camcraft_app::posting::{self, job::{self, HoldChecked, Watch}};

use super::Stamp;
use crate::egui_app::issues_card::checks_cache::Key;
use crate::egui_app::post_dialog::PostDialogState;
use crate::egui_app::post_dialog_tabs::post_verdict::{Inputs, Reading, Verdict};
use crate::state::State;

/// How long the document and the dialog stand still before a hold starts.
pub(crate) const DEBOUNCE: Duration = Duration::from_millis(300);

/// The last answer, and the hold that is waiting or running.
pub(crate) struct Hold {
    reading: Option<Reading>,
    waiting: Option<Waiting>,
    running: Option<Running>,
    /// A dropped hold: it has no listener and ends at its next stop point.
    stopping: Option<JoinHandle<()>>,
    pub(crate) debounce: Duration,
    /// For tests: runs on the next worker before its hold.
    pub(crate) before: Option<BeforeRun>,
    /// For tests: workers started, and holds run on this thread.
    #[cfg(test)]
    pub(crate) starts: usize,
    #[cfg(test)]
    pub(crate) in_window: usize,
}

struct Waiting {
    key: Key,
    inputs: Inputs,
    per_op: bool,
    since: Instant,
}

struct Running {
    /// Taken with the copy, in the same frame.
    key: Key,
    stamp: Stamp,
    inputs: Inputs,
    per_op: bool,
    rx: Receiver<HoldChecked>,
    worker: JoinHandle<()>,
    watch: Arc<Watch>,
}

impl Default for Hold {
    fn default() -> Self {
        Self {
            reading: None,
            waiting: None,
            running: None,
            stopping: None,
            debounce: DEBOUNCE,
            before: None,
            #[cfg(test)]
            starts: 0,
            #[cfg(test)]
            in_window: 0,
        }
    }
}

impl Hold {
    /// The last answer. It says nothing about the document before its stamp
    /// and key are compared with it.
    pub(crate) fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// A hold waits or runs: the window keeps drawing until it answers.
    pub(crate) fn busy(&self) -> bool {
        self.waiting.is_some() || self.running.is_some()
    }

    #[cfg(test)]
    pub(crate) fn running(&self) -> bool {
        self.running.is_some()
    }

    #[cfg(test)]
    pub(crate) fn watch(&self) -> Option<Arc<Watch>> {
        self.running.as_ref().map(|run| Arc::clone(&run.watch))
    }

    #[cfg(test)]
    pub(crate) fn waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Drop the waiting and the running hold. Nothing of them is kept.
    pub(super) fn cancel(&mut self) {
        self.waiting = None;
        if let Some(run) = self.running.take() {
            run.watch.stop();
            self.stopping = Some(run.worker);
        }
    }

    /// Drop the hold and the last answer: a dialog that opens asks anew.
    pub(crate) fn forget(&mut self) {
        self.cancel();
        self.reading = None;
    }

    fn stopping(&mut self) -> bool {
        if self.stopping.as_ref().is_some_and(JoinHandle::is_finished) {
            self.stopping = None;
        }
        self.stopping.is_some()
    }

    /// Ask for a hold of this key and these inputs. The same ask again
    /// changes nothing; a different one restarts the wait and drops a hold
    /// that runs for an older one.
    fn ask(&mut self, key: Key, dlg: &PostDialogState) {
        if self.waiting.as_ref().is_some_and(|w| w.key == key && w.inputs.same(dlg) && w.per_op == dlg.options.per_op) {
            return;
        }
        if self.running.as_ref().is_some_and(|r| r.key != key || !r.inputs.same(dlg)) {
            self.cancel();
        }
        if self.running.is_none() {
            self.waiting = Some(Waiting { key, inputs: Inputs::of(dlg), per_op: dlg.options.per_op, since: Instant::now() });
        }
    }
}

impl State {
    /// The verdict of the open dialog. A reading of this document and these
    /// inputs is returned as it is. Changes that Post applies first are not
    /// judged. Otherwise the hold runs: in the window when the job cannot
    /// take it, else on the job after the debounce, and the verdict is
    /// `Checking` until it answers.
    pub(crate) fn hold_verdict(&mut self, dlg: &PostDialogState) -> Verdict {
        let (key, stamp) = (Key::of(self), self.post_stamp());
        let fresh = self.post_jobs.hold.reading().filter(|r| r.key == key && r.stamp == stamp && r.inputs.same(dlg));
        if let Some(r) = fresh {
            return r.verdict.clone();
        }
        let reading = if !Inputs::of(&PostDialogState::open(self)).same(dlg) {
            Reading::unapplied(self, key, dlg)
        } else if self.in_window_hold() {
            let hold = self.hold_here(dlg.options.per_op);
            Reading::new(self, key, dlg, hold)
        } else {
            self.post_jobs.hold.ask(key, dlg);
            return Verdict::Checking;
        };
        let verdict = reading.verdict.clone();
        self.post_jobs.hold.reading = Some(reading);
        verdict
    }

    /// The hold, on this thread: the window's own path.
    fn hold_here(&mut self, per_op: bool) -> Result<Option<String>, String> {
        #[cfg(test)]
        {
            self.post_jobs.hold.in_window += 1;
        }
        posting::post_hold(&self.world, per_op)
    }

    /// The hold runs in the window: background posting is off, or the job
    /// cannot take this document.
    fn in_window_hold(&self) -> bool {
        !self.post_jobs.background || job::hold_in_window(&self.world).is_some()
    }

    /// Start the waiting hold when it has stood still long enough, and keep
    /// the answer of a running one. Returns whether the verdict changed.
    pub(crate) fn advance_hold(&mut self) -> bool {
        if self.post_dialog.is_none() {
            self.post_jobs.hold.waiting = None; // no dialog asks for a verdict
        }
        self.land_hold() | self.start_hold()
    }

    fn land_hold(&mut self) -> bool {
        let Some(run) = &self.post_jobs.hold.running else { return false };
        let checked = match run.rx.try_recv() {
            Ok(checked) => checked,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => HoldChecked::Held(Err(job::STOPPED.to_owned())),
        };
        let Some(run) = self.post_jobs.hold.running.take() else { return false };
        // A hold of an older document or of other inputs is dropped, not shown.
        if run.stamp != self.post_stamp() || run.key != Key::of(self) {
            return true;
        }
        match checked {
            HoldChecked::Held(hold) => {
                let verdict = crate::egui_app::post_dialog_tabs::post_verdict::of_hold(self, &hold);
                let reading = Reading { key: run.key, stamp: run.stamp, inputs: run.inputs, verdict, hold };
                self.post_jobs.hold.reading = Some(reading);
            }
            HoldChecked::NotCopied(why) => {
                // No verdict from the copy: hold in the window, as before.
                diag_warn!("the post hold ran in the window: {}", why.cause);
                self.hold_in_window_now(run.key, run.inputs, run.per_op);
            }
        }
        true
    }

    fn start_hold(&mut self) -> bool {
        let hold = &mut self.post_jobs.hold;
        let settled = hold.waiting.as_ref().is_some_and(|w| w.since.elapsed() >= hold.debounce);
        if hold.running.is_some() || hold.stopping() || !settled {
            return false;
        }
        let Some(wait) = hold.waiting.take() else { return false };
        let (key, stamp) = (Key::of(self), self.post_stamp());
        if key != wait.key {
            return false; // the document moved: the next frame asks again
        }
        let (tx, rx) = mpsc::channel();
        let before = self.post_jobs.hold.before.take();
        let staged = match Staged::of(&self.world) {
            Ok(staged) => staged,
            Err(why) => {
                diag_warn!("the post hold ran in the window: {}", why.cause);
                self.hold_in_window_now(key, wait.inputs, wait.per_op);
                return true;
            }
        };
        let per_op = wait.per_op;
        let watch = Arc::new(Watch::default());
        let shown = Arc::clone(&watch);
        // A send with no listener (a dropped hold) is dropped, by design.
        let work = move || drop(tx.send(job::check_hold(staged, per_op, before, shown)));
        match std::thread::Builder::new().name("post-hold".into()).spawn(work) {
            Ok(worker) => {
                #[cfg(test)]
                {
                    self.post_jobs.hold.starts += 1;
                }
                self.post_jobs.hold.running = Some(Running { key, stamp, inputs: wait.inputs, per_op, rx, worker, watch });
            }
            Err(e) => {
                diag_warn!("the post hold ran in the window: no worker could start: {e}");
                self.hold_in_window_now(key, wait.inputs, per_op);
            }
        }
        true
    }

    fn hold_in_window_now(&mut self, key: Key, inputs: Inputs, per_op: bool) {
        let hold = self.hold_here(per_op);
        let verdict = crate::egui_app::post_dialog_tabs::post_verdict::of_hold(self, &hold);
        let reading = Reading { key, stamp: self.post_stamp(), inputs, verdict, hold };
        self.post_jobs.hold.reading = Some(reading);
    }
}
