//! The check on a worker thread (#2587), so that a window opens at once.
//! A failed or panicked check is an error state, never an empty result.
//! Provenance: our own code over `std::thread`.

use std::thread::{Builder, JoinHandle};

use super::Model;

/// The stack of the worker: the size of a main thread's, which the check
/// runs on in `camcraft-sim`; a spawned thread gets less by default.
const STACK: usize = 8 << 20;

/// Where a check stands.
#[derive(Debug)]
pub enum State {
    Running,
    Done(Box<Model>),
    Failed(String),
}

#[derive(Debug)]
pub struct Job {
    worker: Option<JoinHandle<Result<Model, String>>>,
    state: State,
}

impl Job {
    /// Start `work` on a worker thread.
    pub fn spawn(work: impl FnOnce() -> Result<Model, String> + Send + 'static) -> Self {
        match Builder::new().name("check".to_owned()).stack_size(STACK).spawn(work) {
            Ok(worker) => Self { worker: Some(worker), state: State::Running },
            Err(e) => Self { worker: None, state: State::Failed(format!("the check did not start: {e}")) },
        }
    }

    /// Take the result if the worker has ended, and give the state.
    pub fn poll(&mut self) -> &mut State {
        if let Some(worker) = self.worker.take_if(|w| w.is_finished()) {
            self.state = match worker.join() {
                Ok(Ok(model)) => State::Done(Box::new(model)),
                Ok(Err(e)) => State::Failed(e),
                Err(panic) => {
                    let why = panic
                        .downcast_ref::<&str>()
                        .copied()
                        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
                        .unwrap_or("no message");
                    State::Failed(format!("the check stopped with an internal error: {why}"))
                }
            };
        }
        &mut self.state
    }

    /// The state that the last [`Job::poll`] gave.
    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }
}
