//! #7054 S3: the post runs on a worker, on a copy of the document, so the
//! window does not freeze while the program is checked. The worker writes
//! nothing: the checked program comes back here, and this thread writes it,
//! only if the document is still the one of the press. Cancel, a new
//! document and a newer press stop the job (#7054 S5: at its next stop
//! point, also inside the script run), so nothing is written and the
//! previous file stays. What the job cannot take posts in the window, as
//! before (`posting::job::in_window`, `document_copy::NotCopyable`).
//! Ephemeral UI state: never a command, never in the project file.
//! Provenance: our own code over std's mpsc and threads, the pattern of
//! `gen_worker`; no HSMWorks material.

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;

use camcraft_app::clock::Instant;
use camcraft_app::document_copy::{DocumentPrint, Staged};
use camcraft_app::jobs::BeforeRun;
use camcraft_app::posting::job::{self, Checked, Inputs, PostRequest, Published, Reading, Watch};

use crate::egui_app::post_dialog::PostDialogState;
use crate::state::State;

mod dispatch;
mod hold;
mod land;

/// The status line while the job runs.
pub(crate) const CHECKING: &str = "Post: checking the program - nothing is written yet";
/// The status line while a new post waits for the stopped one.
pub(crate) const WAITING: &str = "the post waits for the cancelled check to stop";
pub(crate) const CANCELLED: &str = "post cancelled - nothing was written, the previous file stays";
/// The refusal of a post whose document changed while it ran.
pub(crate) const STALE: &str = "the document changed while the post was checking it; press Post again";
/// How long the Jobs tab keeps the end of a post, in seconds.
const SHOW_SECS: f64 = 8.0;

/// The history's identity, top and length, the document version, and the
/// session planner choice. [`DocumentPrint`] compares the document itself.
pub(crate) type Stamp = (u64, Option<u64>, usize, u64, bool);

/// One press of Post and the document it was made on.
struct Asked {
    request: PostRequest,
    stamp: Stamp,
    print: DocumentPrint,
    inputs: Inputs,
    copied: bool,
    /// The Post dialog of the press: a refusal brings it back.
    dialog: Option<PostDialogState>,
    since: Instant,
}

struct Running {
    asked: Asked,
    rx: Receiver<Checked>,
    ready: Option<Checked>,
    worker: JoinHandle<()>,
    /// The stage of the check, and the stop that ends it.
    watch: Arc<Watch>,
}

struct Queued {
    asked: Asked,
    route: Route,
}

enum Route {
    Check(Box<Staged>),
    Window(Option<String>),
}

struct Stopping {
    request: PostRequest,
    since: Instant,
    worker: JoinHandle<()>,
    watch: Arc<Watch>,
}

/// How a post of the job ended, for the Jobs tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostEnd {
    Written,
    /// Refused, failed or out of date: nothing was written.
    Refused,
    Cancelled,
}

/// The post job: one check at a time, and one press that waits for it.
#[derive(Default)]
pub struct PostJobs {
    /// Off (the default) posts in the window: tests and headless runs see
    /// the file as soon as the queue drains. The shell turns it on.
    pub background: bool,
    running: Option<Running>,
    queued: Option<Queued>,
    /// A dropped check: it has no listener, and ends at its next stop point.
    stopping: Option<Stopping>,
    ended: Option<(PostEnd, Instant)>,
    /// For tests: runs on the next worker before its check.
    pub(crate) before: Option<BeforeRun>,
    /// The Post dialog's hold (#7054 S4).
    pub(crate) hold: hold::Hold,
}

/// What the card and the Jobs row show of the post.
#[derive(Clone, Debug, PartialEq)]
pub struct PostProgress {
    /// "Posting part.nc".
    pub name: String,
    /// It waits for the cancelled check to stop.
    pub waiting: bool,
    /// It was cancelled, and its worker has not ended yet.
    pub stopping: bool,
    pub secs: f64,
    /// Where the check is.
    pub reading: Reading,
}

impl PostJobs {
    /// A post is checked or waits.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.queued.is_some()
    }

    /// A native timer also owns a cancelled worker until it stops.
    pub(crate) fn needs_poll(&self) -> bool {
        self.busy() || self.stopping.is_some()
    }

    /// The file a live MCP post must wait for, including a stopped check
    /// that still owns its worker.
    pub(crate) fn active_target(&self) -> Option<&Path> {
        self.running.as_ref().map(|run| run.asked.request.target())
            .or_else(|| self.stopping.as_ref().filter(|stop| !stop.worker.is_finished()).map(|stop| stop.request.target()))
            .or_else(|| self.queued.as_ref().map(|queued| queued.asked.request.target()))
    }

    /// Drop the running check and the waiting press: nothing of them is
    /// written. Returns whether there was one.
    pub(crate) fn stop(&mut self) -> bool {
        let was = self.busy();
        self.hold.cancel(); // a press of Post, a new document or Quit drops the hold
        self.queued = None;
        self.ended = None;
        if let Some(run) = self.running.take() {
            run.watch.stop();
            self.stopping = Some(Stopping { request: run.asked.request, since: run.asked.since, worker: run.worker, watch: run.watch });
        }
        was
    }

    /// The dropped check still runs on its worker.
    fn stopping(&mut self) -> bool {
        if self.stopping.as_ref().is_some_and(|stop| stop.worker.is_finished()) {
            self.stopping = None;
        }
        self.stopping.is_some()
    }

    /// How the last post ended and how many seconds ago, for a short time.
    pub(crate) fn ended(&self) -> Option<(PostEnd, f64)> {
        self.ended.map(|(end, at)| (end, at.elapsed().as_secs_f64())).filter(|(_, ago)| *ago < SHOW_SECS)
    }
}

#[cfg(test)]
thread_local! {
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how often this thread read the whole document for a post.
#[cfg(test)]
pub(crate) fn document_reads() -> usize {
    READS.with(std::cell::Cell::get)
}

fn count_read() {
    #[cfg(test)]
    READS.with(|n| n.set(n.get() + 1));
}

#[cfg(test)]
impl PostJobs {
    /// Wait until the dropped check has ended.
    pub(crate) fn join_stopped(&mut self) {
        if let Some(stop) = self.stopping.take() {
            let _ = stop.worker.join();
        }
    }

    /// The watch of the running check.
    pub(crate) fn watch(&self) -> Option<Arc<Watch>> {
        self.running.as_ref().map(|run| Arc::clone(&run.watch))
    }

    /// Wait until the running check has sent its answer, and keep it there.
    pub(crate) fn wait_checked(&self) {
        while self.running.as_ref().is_some_and(|r| !r.worker.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Give the running job this answer (`None`: its worker is lost).
    pub(crate) fn answer(&mut self, checked: Option<Checked>) {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(checked) = checked {
            let _ = tx.send(checked);
        }
        if let Some(run) = self.running.as_mut() {
            run.rx = rx;
        }
    }
}

impl State {
    /// The post in work, `None` while there is none. A cancelled post is
    /// in work until its worker ends.
    #[must_use]
    pub fn post_progress(&self) -> Option<PostProgress> {
        let jobs = &self.post_jobs;
        let live = jobs.running.as_ref().map(|r| (&r.asked.request, r.asked.since, r.watch.reading()));
        let queued = jobs.queued.as_ref().map(|q| (&q.asked.request, q.asked.since, Reading::default()));
        let stopping = jobs.stopping.as_ref().filter(|s| !s.worker.is_finished()).map(|s| (&s.request, s.since, s.watch.reading()));
        let (request, since, reading) = live.or(queued).or(stopping)?;
        let what = match request {
            PostRequest::Program(path) => path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            PostRequest::PerOp { program, .. } => program.clone(),
        };
        Some(PostProgress {
            name: format!("Posting {what}"),
            waiting: jobs.running.is_none() && jobs.queued.is_some(),
            stopping: !jobs.busy(),
            secs: since.elapsed().as_secs_f64(),
            reading,
        })
    }

    pub(crate) fn post_stamp(&self) -> Stamp {
        // A queued window post can read this choice, which the project does not save.
        let planner = camcraft_app::operation::planner_choice::planner_choice(&self.world);
        (self.history.identity(), self.history.top_id(), self.history.done_len(), self.doc_version, planner)
    }

    /// The document is still the one of this press.
    fn still_asked(&self, asked: &Asked) -> bool {
        count_read();
        self.post_stamp() == asked.stamp && if asked.copied {
            asked.print.still(&self.world)
        } else {
            DocumentPrint::of_live(&self.world).is_ok_and(|print| print == asked.print)
        }
    }

    /// The user's Cancel on the card or the Jobs row.
    pub(crate) fn cancel_post(&mut self) {
        if self.post_jobs.stop() {
            self.post_jobs.ended = Some((PostEnd::Cancelled, Instant::now()));
            *self.status = CANCELLED.to_owned();
            self.resume_document_quit();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn needs_post_timer(&self) -> bool {
        use crate::state::CommandKind;
        self.post_jobs.needs_poll() || self.pending.iter().any(|command| matches!(command,
            CommandKind::PostProgramFile(_) | CommandKind::PostProgramFolder(_)
            | CommandKind::ApplyPostDialog { post_path: Some(_), .. }
            | CommandKind::ApplyPostDialog { per_op_dir: Some(_), .. }))
    }

    /// The post timer preserves queued window commands without polling the
    /// generation, import or other frame services.
    pub(crate) fn drain_window_commands(&mut self) {
        self.sync_planner_choice();
        while let Some(action) = self.pending.pop_front() {
            let _span = crate::frame_cost::span("commands/run");
            self.run(action);
        }
    }

    /// The non-interactive drain also lands completed posts. Interactive
    /// shells split the drain around input processing.
    pub fn drain_actions(&mut self) {
        self.drain_frame_actions();
        self.advance_hold();
        self.advance_post(false);
        self.resume_document_quit();
    }

    pub(crate) fn accept_quit(&mut self) {
        self.post_jobs.stop();
        self.request_quit = true;
    }

    /// Land only after the onscreen Cancel controls saw this frame's input.
    /// Returns whether another frame should show the outcome.
    pub(crate) fn finish_post_frame(&mut self) -> bool {
        let advanced = self.advance_hold() | self.advance_post(true);
        self.resume_document_quit();
        advanced
    }

    fn advance_post(&mut self, interactive: bool) -> bool {
        let _span = crate::frame_cost::span("commands/post");
        if !self.pending.is_empty() {
            return false;
        }
        let dropped = self.post_jobs.stopping.is_some();
        if let Some(run) = &mut self.post_jobs.running {
            let newly_ready = run.ready.is_none();
            if newly_ready {
                run.ready = Some(match run.rx.try_recv() {
                    Ok(checked) => checked,
                    Err(TryRecvError::Empty) => return false,
                    Err(TryRecvError::Disconnected) => Checked::Refused(job::STOPPED.into()),
                });
            }
            // Give a result discovered on a hover frame one more input
            // frame, so the next primary press can cancel it.
            if interactive && newly_ready {
                return true;
            }
            if let Some(run) = self.post_jobs.running.take()
                && let Some(checked) = run.ready
            {
                self.land_post(run.asked, checked);
            }
        } else if !self.post_jobs.stopping() && let Some(queued) = self.post_jobs.queued.take()
        {
            if self.still_asked(&queued.asked) {
                self.start_post(queued.asked, queued.route);
            } else {
                self.refuse_stale(queued.asked);
            }
        } else {
            // The end of a cancelled worker takes its card away.
            return dropped && self.post_jobs.stopping.is_none();
        }
        true
    }

    /// The one place where a checked post is written. The document must
    /// still be the one of the press, whatever the check says: an answer
    /// about an older document is not shown as one about this document.
    fn land_post(&mut self, asked: Asked, checked: Checked) {
        if !self.still_asked(&asked) {
            return self.refuse_stale(asked);
        }
        let published = match checked {
            Checked::Passed(post) => job::publish(post).map_err(Into::into),
            Checked::Refused(why) => Err(asked.inputs.verify_scripts().err().map_or(why, Into::into)),
            Checked::NotCopied(why) => return self.fallback_post(asked, Some(&why.cause)),
        };
        let out = match (published, asked.request) {
            (Ok(Published::Mounts(files)), request) => self.show_program_post(request.target().to_path_buf(), Ok(files)),
            (Ok(Published::PerOp(files, left)), request) => self.show_per_op_post(request.target().to_path_buf(), Ok((files, left))),
            (Err(why), PostRequest::Program(path)) => self.show_program_post(path, Err(why)),
            (Err(why), PostRequest::PerOp { dir, .. }) => self.show_per_op_post(dir, Err(why)),
        };
        self.end_post(asked.dialog, out);
    }

    fn end_post(&mut self, dialog: Option<PostDialogState>, out: bool) {
        self.post_jobs.ended = Some((if out { PostEnd::Written } else { PostEnd::Refused }, Instant::now()));
        self.return_dialog(dialog, out);
    }

    /// Nothing is written: the document is not the one of the press.
    fn refuse_stale(&mut self, asked: Asked) {
        diag_warn!("post not written: {STALE}");
        *self.status = format!("post not written - {STALE}");
        let target = asked.request.target().to_path_buf();
        self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, target, STALE.to_owned()));
        self.end_post(asked.dialog, false);
    }
}
