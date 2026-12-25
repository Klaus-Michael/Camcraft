//! Route a Post press and keep its place while an earlier check stops.
//! Provenance: CamCraft’s post-job review and its existing job state.

use std::sync::{Arc, mpsc};

use camcraft_app::document_copy::{DocumentPrint, Staged};
use camcraft_app::post_run::{run_post, PostTarget};
use camcraft_app::posting;
use camcraft_app::posting::job::{self, InWindow, Inputs, PostRequest};

use super::{Asked, Queued, Route, Running, CHECKING, WAITING, count_read};
use crate::egui_app::post_dialog::PostDialogState;
use crate::state::State;

impl State {
    /// A new press drops the previous result. A fallback has the same place
    /// in the queue as a worker post when the previous worker is stopping.
    pub(crate) fn post(&mut self, request: PostRequest) {
        if self.request_quit {
            return;
        }
        self.post_jobs.stop();
        let waiting = self.post_jobs.stopping();
        let route = self.route_post(&request);
        if !waiting && let Route::Window(cause) = route {
            self.post_in_window(request, cause.as_deref());
            return;
        }
        let print = match &route {
            Route::Check(staged) => staged.print(),
            Route::Window(_) => DocumentPrint::of_live(&self.world),
        };
        let print = match print {
            Ok(print) => print,
            Err(why) if !waiting => {
                self.post_in_window(request, Some(&why.cause));
                return;
            }
            Err(why) => {
                self.show_post_error(request, why.cause);
                return;
            }
        };
        let asked = Asked {
            inputs: Inputs::capture(&self.world, &request),
            request,
            stamp: self.post_stamp(),
            print,
            copied: matches!(route, Route::Check(_)),
            dialog: None,
            since: camcraft_app::clock::Instant::now(),
        };
        if waiting {
            *self.status = WAITING.to_owned();
            self.post_jobs.queued = Some(Queued { asked, route });
        } else {
            self.start_post(asked, route);
        }
    }

    fn route_post(&self, request: &PostRequest) -> Route {
        if !self.post_jobs.background {
            return Route::Window(None);
        }
        match job::in_window(&self.world, request) {
            Some(InWindow::Refuses) => Route::Window(None),
            Some(InWindow::Because(cause)) => Route::Window(Some(cause)),
            None => {
                count_read();
                match Staged::of(&self.world) {
                    Ok(staged) => Route::Check(Box::new(staged)),
                    Err(why) => Route::Window(Some(why.cause)),
                }
            }
        }
    }

    pub(super) fn start_post(&mut self, asked: Asked, route: Route) {
        match route {
            Route::Check(staged) => self.start_check(asked, *staged),
            Route::Window(cause) => self.fallback_post(asked, cause.as_deref()),
        }
    }

    pub(super) fn fallback_post(&mut self, asked: Asked, cause: Option<&str>) {
        let refusal = job::early_refusal(&self.world, &asked.request).or_else(|| asked.inputs.verify().err());
        let out = match refusal {
            Some(why) => self.show_post_error(asked.request, why),
            None => asked.inputs.with_window_destinations(|| self.post_in_window(asked.request, cause)),
        };
        self.end_post(asked.dialog, out);
    }

    fn show_post_error(&mut self, request: PostRequest, why: String) -> bool {
        match request {
            PostRequest::Program(path) => self.show_program_post(path, Err(why.into())),
            PostRequest::PerOp { dir, .. } => self.show_per_op_post(dir, Err(why.into())),
        }
    }

    fn start_check(&mut self, asked: Asked, staged: Staged) {
        let (tx, rx) = mpsc::channel();
        let (request, before) = (asked.request.clone(), self.post_jobs.before.take());
        let inputs = asked.inputs.clone();
        let watch = Arc::new(job::Watch::default());
        let shown = Arc::clone(&watch);
        // A send with no listener (Cancel) is dropped, by design.
        let work = move || drop(tx.send(job::check_with_inputs(staged, request, before, inputs, shown)));
        match std::thread::Builder::new().name("post".into()).spawn(work) {
            Ok(worker) => {
                *self.status = CHECKING.to_owned();
                self.post_jobs.running = Some(Running { asked, rx, ready: None, worker, watch });
            }
            Err(e) => {
                self.fallback_post(asked, Some(&format!("no worker could start: {e}")));
            }
        }
    }

    /// The post in the window: the whole post on this thread. `cause`: why
    /// it did not run on the job. Returns whether a program went out.
    fn post_in_window(&mut self, request: PostRequest, cause: Option<&str>) -> bool {
        count_read();
        // #6896 (partial): the post orchestration the script verb runs too.
        // The background job (`job::check_with_inputs`) still picks its
        // writer on its own.
        let out = match request {
            PostRequest::Program(path) => {
                // #5859: a refusal keeps its findings through `run_post`.
                let result = run_post(&self.world, PostTarget::Mounts(&path), None, None)
                    .and_then(|run| run.files.into_mounts().map_err(Into::into));
                self.show_program_post(path, result)
            }
            PostRequest::PerOp { dir, program } => {
                let target = PostTarget::PerOp { dir: &dir, program: &program };
                let result = run_post(&self.world, target, None, None).and_then(|run| run.files.into_per_op().map_err(Into::into)).map(|files| {
                    let left = posting::leftover_files(&dir, &program, &files);
                    (files, left)
                });
                self.show_per_op_post(dir, result)
            }
        };
        if let Some(cause) = cause {
            diag_warn!("the post ran in the window: {cause}");
            if out {
                self.status.push_str(&format!("; the post ran in the window: {cause}"));
            }
        }
        out
    }

    /// Hold the Post dialog while its post is in work (#7054). Returns
    /// whether a post is in work; then its result comes later.
    pub(crate) fn hold_post_dialog(&mut self) -> bool {
        let jobs = &mut self.post_jobs;
        let Some(asked) = jobs.running.as_mut().map(|r| &mut r.asked).or(jobs.queued.as_mut().map(|q| &mut q.asked)) else { return false };
        asked.dialog = self.post_dialog.take();
        true
    }

    /// A refusal brings the dialog of the press back, with its word, as
    /// the post in the window keeps it open. A newer dialog stays.
    pub(super) fn return_dialog(&mut self, dialog: Option<PostDialogState>, out: bool) {
        if let (false, None, Some(mut dialog)) = (out, &self.post_dialog, dialog) {
            // The post file can have changed on the disk since the last reading, and no key sees
            // it: the dialog that comes back holds anew, as one that opens does (#8720).
            self.post_jobs.hold.forget();
            dialog.error = Some(crate::status_reasons::word_line("Post refused"));
            self.post_dialog = Some(dialog);
        }
    }

}
