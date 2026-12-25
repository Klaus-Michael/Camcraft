//! #7432: the workers' results while nothing is drawn. A minimised or
//! covered (occluded) window draws no frame, and the frame is where the
//! import and generation workers are polled, so a finished import, a
//! finished generation or a finished "Regenerate all" round waited for the
//! window to show again. While the window is hidden and a worker is busy,
//! the native event loop wakes on a short timer and calls `wake`, which
//! polls those workers (landing a result and starting the next round or
//! queued job) without a draw. No timer runs when no worker is busy, and a
//! drawn frame gets no extra work: the frame polls as before.
//! Provenance: our own code over our own workers (`poll_import`,
//! `poll_generation`); the timer is winit's `ControlFlow::WaitUntil`.

use std::time::Duration;

use camcraft_app::clock::Instant;

use crate::state::State;

/// The hidden window's poll interval: the frame timer's import interval
/// (`view_pass::redraw_delay`), so a hidden result lands as soon as a
/// visible one would.
pub(crate) const INTERVAL: Duration = Duration::from_millis(50);

/// An import or a generation (one job, the queue, or a batch) runs or waits.
#[must_use]
pub(crate) fn busy(state: &State) -> bool {
    state.import_in_progress() || state.gen_jobs.busy()
}

/// One wake of a hidden window: poll the workers once, then the time of the
/// next wake, or `None` when no worker is busy (the loop waits for an
/// event). Polls nothing when no worker is busy.
pub(crate) fn wake(state: &mut State, now: Instant) -> Option<Instant> {
    if !busy(state) {
        return None;
    }
    state.poll_workers();
    if busy(state) { now.checked_add(INTERVAL) } else { None }
}
