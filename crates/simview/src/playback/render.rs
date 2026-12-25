//! The picture of the cut stock, traced on a thread of its own: the newest
//! request wins, and the UI never waits. The stock has no target here, so
//! the march classes each pixel "not judged": only its shade is used.
//! Provenance: `camcraft_sim::stock_sim`'s preview march; our own
//! latest-wins mailbox over std threads.

use std::num::NonZero;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{Builder, JoinHandle, available_parallelism};

use camcraft_sim::field_view::FieldView;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::preview::PreviewCamera;

use super::Camera;

/// One picture to trace.
#[derive(Clone, Debug)]
pub struct Shot {
    pub stock: Arc<FieldView>,
    pub camera: Camera,
    pub w: u32,
    pub h: u32,
    /// The playhead that the stock is cut to.
    pub at: usize,
    pub frac: f64,
}

/// A traced picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// As its [`Shot`]: what is drawn over the picture uses these.
    pub camera: Camera,
    pub at: usize,
    pub frac: f64,
    pub w: u32,
    pub h: u32,
    /// For each pixel, row 0 on top: 0 where no material is seen, else
    /// the light on it, 1 to 255.
    pub shade: Vec<u8>,
    /// Pixels that the march could not answer. They are left blank.
    pub unresolved: usize,
}

/// The camera of the rows `from..to` of a frame `h` high: its rays are
/// those of the whole frame's pixels in these rows.
fn band(camera: PreviewCamera, from: u32, to: u32, h: u32) -> PreviewCamera {
    let (from, rows, h) = (f64::from(from), f64::from(to - from), f64::from(h));
    let k = (1.0 - (2.0 * from + rows) / h) * camera.tan_half_fov;
    let (f, u) = (camera.fwd, camera.up);
    PreviewCamera {
        fwd: Point3::new(f.x + u.x * k, f.y + u.y * k, f.z + u.z * k),
        tan_half_fov: camera.tan_half_fov * rows / h,
        ..camera
    }
}

/// Trace `shot`, in bands of rows on all cores but one, since the march
/// uses one thread.
///
/// # Errors
/// A camera that is not finite, an empty frame, or the refusal of the
/// preview march.
pub fn trace(shot: &Shot) -> Result<Picture, String> {
    let camera = shot.camera.preview().ok_or("the camera is not finite")?;
    let (w, h) = (shot.w, shot.h);
    if w == 0 || h == 0 {
        return Err("the picture has no pixel".to_owned());
    }
    let threads = available_parallelism().map_or(1, NonZero::get).saturating_sub(1).max(1);
    let bands = u32::try_from(4 * threads).unwrap_or(1).min(h);
    let row = |i: u32| (u64::from(h) * u64::from(i) / u64::from(bands)) as u32;
    let next = AtomicU32::new(0);
    let march = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= bands {
                return done;
            }
            let eye = band(camera, row(i), row(i + 1), h);
            let seen = shot.stock.stock.preview(None, &eye, w, row(i + 1) - row(i), shot.stock.tol);
            done.push((i, seen.map_err(|e| e.to_string())));
        }
    };
    let mut seen: Vec<_> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(march)).collect();
        let mut seen = march();
        for other in others {
            seen.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        seen
    });
    seen.sort_unstable_by_key(|(i, _)| *i);
    let mut shade = Vec::with_capacity(w as usize * h as usize);
    let mut unresolved = 0;
    for (_, rows) in seen {
        let rows = rows?;
        unresolved += rows.unresolved;
        let light = |(d, s): (&f64, &f32)| if d.is_finite() { 1 + (s.clamp(0.0, 1.0) * 254.0) as u8 } else { 0 };
        shade.extend(rows.depth.iter().zip(&rows.shade).map(light));
    }
    Ok(Picture { camera: shot.camera, at: shot.at, frac: shot.frac, w, h, shade, unresolved })
}

#[derive(Default)]
struct Mail {
    wanted: Option<Shot>,
    done: Option<Result<Picture, String>>,
    stop: bool,
}

#[derive(Default)]
struct Shared {
    mail: Mutex<Mail>,
    wake: Condvar,
}

/// The tracing thread. Dropping it stops the thread after its picture,
/// without waiting for it.
pub struct Tracer {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Tracer {
    /// # Errors
    /// No thread could be started.
    pub fn spawn() -> Result<Self, String> {
        let shared = Arc::new(Shared::default());
        let inner = Arc::clone(&shared);
        let worker = Builder::new().name("picture".to_owned()).spawn(move || run(&inner)).map_err(|e| format!("the picture thread did not start: {e}"))?;
        Ok(Self { shared, worker: Some(worker) })
    }

    /// Ask for `shot` in place of any request that is not started yet.
    pub fn request(&self, shot: Shot) {
        if let Ok(mut mail) = self.shared.mail.lock() {
            mail.wanted = Some(shot);
            self.shared.wake.notify_one();
        }
    }

    /// The newest picture since the last take. A lost thread is an error.
    pub fn take(&self) -> Option<Result<Picture, String>> {
        let lost = || Err("the picture thread stopped".to_owned());
        let Ok(mut mail) = self.shared.mail.lock() else { return Some(lost()) };
        mail.done.take().or_else(|| self.worker.as_ref().is_some_and(JoinHandle::is_finished).then(lost))
    }
}

impl Drop for Tracer {
    fn drop(&mut self) {
        if let Ok(mut mail) = self.shared.mail.lock() {
            mail.stop = true;
        }
        self.shared.wake.notify_all();
    }
}

fn next(shared: &Shared) -> Option<Shot> {
    let mut mail = shared.mail.lock().ok()?;
    loop {
        if mail.stop {
            return None;
        }
        if let Some(shot) = mail.wanted.take() {
            return Some(shot);
        }
        mail = shared.wake.wait(mail).ok()?;
    }
}

fn run(shared: &Shared) {
    while let Some(shot) = next(shared) {
        let traced = catch_unwind(AssertUnwindSafe(|| trace(&shot))).unwrap_or_else(|_| Err("the picture stopped with an internal error".to_owned()));
        if let Ok(mut mail) = shared.mail.lock() {
            mail.done = Some(traced);
        }
    }
}
