//! #7054 S5: how far a post on a worker is, and the stop that ends it. The
//! caller that runs a post on its own thread shares a [`Watch`] with it
//! and installs it for that thread with [`Scope::install`]. The post says
//! each stage with [`enter`]; the script engine counts its records and
//! looks for a stop at each one, and inside one hook at each
//! [`HOOK_BUDGET`] of the script's own work. A callback that a built-in
//! runs (`forEach`, `sort`, `replace`) is outside that budget: boa runs the
//! whole built-in in one go and has no look inside it, so there a stop
//! waits for the built-in to end.
//!
//! A stop is a refusal ([`STOPPED`]), never a pass, and it is final: once
//! set, each later stage and each later script call refuses too. A thread
//! with no scope (the window, the CLI, MCP) reports nowhere and never
//! stops, and its scripts run exactly as without this module.
//!
//! Only the run of the program itself can stop inside a script
//! (`Script::watched`). A script that is loaded for its manifest alone runs
//! to its end: those answers are kept for later posts of the process, and
//! a stop must never be kept as an answer.
//!
//! Provenance: our own design, the per-thread scope of
//! `camcraft_motion::cancel`; the stop inside a hook is the published
//! budget evaluation of boa_engine (`Script::evaluate_async_with_budget`).

use std::cell::RefCell;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use boa_engine::{Context, JsValue, Source};

use crate::post::js::Script;
use crate::post::PostError;

/// The words of a stopped post.
pub const STOPPED: &str = "the post was cancelled - nothing was written";

/// The script work between two looks at the stop, in boa's instruction
/// costs: about a millisecond.
const HOOK_BUDGET: u32 = 50_000;

/// What the post is doing. The stages come in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// The copy of the document is made.
    #[default]
    Copying,
    /// The operations' streams are built.
    Streams,
    /// The stock is cut by operation `at` of `of`, then the other checks.
    Stock { at: usize, of: usize },
    /// The post script writes mount `at` of `of`.
    Mount { at: usize, of: usize },
    /// The post script writes the file of operation `at` of `of`.
    File { at: usize, of: usize },
    /// Every check passed. Nothing is written: the caller can still refuse.
    Checked,
    /// The program goes to its file.
    Writing,
}

/// One reading: the stage, and the records of the script run in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub stage: Stage,
    pub record: usize,
    pub records: usize,
}

/// Part `at` (from 1) of `of`, `inner` of it done, as 0 to 1.
fn part(at: usize, of: usize, inner: f32) -> f32 {
    if of == 0 { return 0.0; }
    ((at.saturating_sub(1) as f32 + inner) / of as f32).clamp(0.0, 1.0)
}

impl Reading {
    /// The whole post as 0 to 1, for a meter. The shares are the measured
    /// ones of a long post, where the script run takes most of the time.
    /// It never reads 1: a post that is complete has no reading, and only
    /// one that passed every check comes to [`Stage::Checked`].
    #[must_use]
    pub fn fraction(&self) -> f32 {
        match self.stage {
            Stage::Copying => 0.0,
            Stage::Streams => 0.02,
            Stage::Stock { at, of } => 0.05 + 0.15 * part(at, of, 0.0),
            Stage::Mount { at, of } | Stage::File { at, of } => {
                0.20 + 0.75 * part(at, of, part(self.record, self.records, 0.0))
            }
            Stage::Checked => 0.97,
            Stage::Writing => 0.99,
        }
    }
}

/// One post on a worker, shared with the thread that shows it.
#[derive(Debug, Default)]
pub struct Watch {
    stop: AtomicBool,
    now: Mutex<Reading>,
    /// For tests: a stop that comes when the post enters this stage.
    stop_at: Mutex<Option<Stage>>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watch {
    /// End the post at its next look. It cannot be taken back.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// The post is told to end.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Where the post is.
    #[must_use]
    pub fn reading(&self) -> Reading {
        *held(&self.now)
    }

    /// For tests: a [`Watch::stop`] that comes when the post enters `stage`.
    pub fn stop_at(&self, stage: Stage) {
        *held(&self.stop_at) = Some(stage);
    }

    fn look(&self) -> Result<(), String> {
        if self.stopped() { Err(STOPPED.to_owned()) } else { Ok(()) }
    }

    /// The post starts `stage`, a stop point: a stopped post refuses here.
    /// The reading takes the stage first, so a post that goes on after its
    /// stop shows.
    pub fn enter(&self, stage: Stage) -> Result<(), String> {
        *held(&self.now) = Reading { stage, ..Reading::default() };
        if *held(&self.stop_at) == Some(stage) {
            self.stop();
        }
        self.look()
    }

    /// The script comes to `record` of `records` in this stage.
    pub fn count(&self, record: usize, records: usize) {
        let mut now = held(&self.now);
        (now.record, now.records) = (record, records);
    }
}

thread_local! {
    static WATCH: RefCell<Option<Arc<Watch>>> = const { RefCell::new(None) };
}

/// The watch of this thread while the scope lives. Drop restores the one
/// that was there before.
#[must_use = "the watch is uninstalled when the scope drops"]
pub struct Scope {
    prev: Option<Arc<Watch>>,
}

impl Scope {
    pub fn install(watch: Arc<Watch>) -> Self {
        Self { prev: WATCH.with(|w| w.borrow_mut().replace(watch)) }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = self.prev.take();
        WATCH.with(|w| *w.borrow_mut() = prev);
    }
}

fn current() -> Option<Arc<Watch>> {
    WATCH.with(|w| w.borrow().clone())
}

/// This thread's post starts `stage`: `Err(STOPPED)` when it was stopped.
pub fn enter(stage: Stage) -> Result<(), String> {
    current().map_or(Ok(()), |w| w.enter(stage))
}

/// A stop point inside a stage.
pub fn check() -> Result<(), String> {
    current().map_or(Ok(()), |w| w.look())
}

/// This thread's post was stopped: an answer made now may be half made.
#[must_use]
pub fn stopped() -> bool {
    current().is_some_and(|w| w.stopped())
}

/// [`Watch::look`] in the engine's error, for a script that may have one.
pub(crate) fn look(watch: Option<&Watch>) -> Result<(), PostError> {
    watch.map_or(Ok(()), |w| w.look().map_err(PostError::Refused))
}

/// Run `src` in `ctx`. With a watch the script yields at each
/// [`HOOK_BUDGET`], and a stop leaves it there: `ctx` then holds a half-run
/// script, and each later call refuses before it runs anything.
pub(crate) fn eval(ctx: &mut Context, src: &str, watch: Option<&Watch>) -> Result<JsValue, PostError> {
    let failed = |e: boa_engine::JsError| PostError::Script(format!("{e}"));
    let src = Source::from_bytes(src.as_bytes());
    let Some(watch) = watch else { return ctx.eval(src).map_err(failed) };
    look(Some(watch))?;
    let script = boa_engine::Script::parse(src, None, ctx).map_err(failed)?;
    let mut run = std::pin::pin!(script.evaluate_async_with_budget(ctx, HOOK_BUDGET));
    let mut poll = std::task::Context::from_waker(Waker::noop());
    loop {
        match run.as_mut().poll(&mut poll) {
            Poll::Ready(done) => return done.map_err(failed),
            Poll::Pending => look(Some(watch))?,
        }
    }
}

impl Script {
    /// This script writes the program: it stops when this thread's post is
    /// stopped, and its records count on the watch.
    pub(crate) fn watched(mut self) -> Self {
        self.output_budget.watch = current();
        self
    }

    /// The driver comes to record `i` of `of`: a stop point, and the lines
    /// written so far.
    pub(crate) fn at_record(&mut self, i: usize, of: usize) -> Result<usize, PostError> {
        if let Some(watch) = &self.output_budget.watch {
            watch.count(i, of);
        }
        self.out_len()
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
