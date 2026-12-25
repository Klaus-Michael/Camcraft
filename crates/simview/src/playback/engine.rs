//! The two threads of the 3D playback (#2587), driven by a poll that
//! never waits: the sim crate's worker cuts to the playhead, and the
//! tracer draws the newest cut. Either one's failure is kept by name.
//! Provenance: our own glue over `camcraft_sim::play_worker`.

use std::sync::Arc;
use std::thread::Builder;

use camcraft_sim::play_worker::{PlayFrame, PlayWorker};

use super::{Camera, Picture, Playback, Shot, Tracer};

/// The worker that cuts. Its drop joins its thread, and a stock that is
/// being built does not read the stop flag, so that takes seconds: it is
/// dropped on a thread of its own, and no caller waits.
struct Detached(Option<PlayWorker>);

impl Drop for Detached {
    fn drop(&mut self) {
        let Some(worker) = self.0.take() else { return };
        // A spawn that fails drops the closure, and the worker in it, here:
        // the caller then waits for the join. No thread is left to hand it to.
        if let Err(e) = Builder::new().name("playback-close".to_owned()).spawn(move || drop(worker)) {
            eprintln!("camcraft-sim: the thread that closes the playback did not start: {e}");
        }
    }
}

pub struct Engine {
    worker: Detached,
    tracer: Tracer,
    frame: Option<PlayFrame>,
    /// What the last shot asked for.
    sent: Option<(usize, u64, Camera, u32, u32)>,
    picture: Option<Picture>,
}

impl Engine {
    /// # Errors
    /// A thread that could not be started.
    pub fn spawn(playback: &Playback) -> Result<Self, String> {
        // Wrapped at once: a tracer that does not start drops it too.
        let worker = Detached(Some(PlayWorker::spawn(playback.inputs().clone())?));
        Ok(Self { worker, tracer: Tracer::spawn()?, frame: None, sent: None, picture: None })
    }

    /// Ask for a `w` x `h` picture from `camera` with the stock cut to the
    /// playhead, and take what is ready. A new picture answers `true`.
    ///
    /// # Errors
    /// The refusal or the loss of either thread. Drop the engine then.
    pub fn drive(&mut self, at: usize, frac: f64, camera: Camera, w: u32, h: u32) -> Result<bool, String> {
        let Some(worker) = &self.worker.0 else { return Err("the playback worker is closed".to_owned()) };
        worker.request_at(at, frac);
        if let Some(frame) = worker.take() {
            self.frame = Some(frame?);
        }
        let mut new = false;
        if let Some(picture) = self.tracer.take() {
            self.picture = Some(picture?);
            new = true;
        }
        if let Some(frame) = &self.frame {
            let want = (frame.at, frame.frac.to_bits(), camera, w, h);
            if self.sent != Some(want) {
                self.tracer.request(Shot { stock: Arc::clone(&frame.view), camera, w, h, at: frame.at, frac: frame.frac });
                self.sent = Some(want);
            }
        }
        Ok(new)
    }

    /// The newest picture.
    #[must_use]
    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    /// Whether a later [`Engine::drive`] with the same playhead, camera
    /// and size can give something new.
    #[must_use]
    pub fn busy(&self) -> bool {
        let drawn = self.picture.as_ref().map(|p| (p.at, p.frac.to_bits(), p.camera, p.w, p.h));
        self.worker.0.as_ref().is_some_and(PlayWorker::needs_poll) || drawn != self.sent
    }
}
