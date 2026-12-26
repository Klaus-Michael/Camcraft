//! #6717: 3D mouse (3Dconnexion SpaceMouse and friends) navigation:
//! tilt and twist to orbit, push sideways and up/down to pan, push in
//! and pull out to zoom, roll to spin the view, with the on/off switch,
//! the roll switch, the overall speed and the per-axis invert of the
//! settings.
//!
//! The Windows reader (`device`, cfg-gated) decodes the device's reports
//! and publishes the latest six axes here; every frame the shell applies
//! them to the camera while the window is focused ([`update`]), by the
//! mapping in [`mapping`] (the dead zone, the axis directions, the
//! invert and the speed live there, unit-tested without a device).
//!
//! The reader thread is started once by the windowed shell
//! (`shell_window/run.rs`), wakes the event loop while the cap moves and
//! ends at [`shutdown`] when the shell shuts down. A headless or browser
//! build starts nothing: the slot stays empty and [`update`] does
//! nothing, with or without a device plugged in.
//!
//! Provenance: the tuning and the dead zone are SolidCraft's (see
//! [`mapping`]); the discovery and the read loop are ported with
//! attribution in `device`. The wiring and the axis mapping are
//! CamCraft's own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use camcraft_app::clock::Instant;

use crate::state::State;

pub(crate) mod mapping;
#[cfg(target_os = "windows")]
mod device;

/// How old the latest report may be and still move the view: a device
/// that stopped reporting (pulled out without the reader seeing it) must
/// not keep the view moving on its last reading.
const STALE: Duration = Duration::from_secs(1);
/// The longest frame gap one application of motion may span before it is
/// a fresh grip or a stalled loop, not motion: the clock is set, nothing
/// jumps (the mapping clamps again, for its own sake).
const EPISODE_GAP: Duration = Duration::from_millis(250);

/// The latest decoded report, published by the reader thread. Off
/// Windows nothing publishes one (the reader is cfg-gated), so the
/// struct is only constructed by the Windows reader.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) struct Frame {
    axes: [i16; 6],
    at: Instant,
    /// The device's product string, for the word the status line may say.
    #[allow(dead_code)]
    device: String,
}

/// The stop flag: [`shutdown`] sets it, the reader thread checks it
/// between its waits and its reads.
pub(super) static STOP: AtomicBool = AtomicBool::new(false);

/// The reader's view state: the latest report (empty: no device, or
/// the device is gone), when the view last moved by the cap, and
/// whether the shell wants wakes (the switch on and the window
/// focused, set by `update_at` each frame). Kept as one value so a
/// test can drive it directly without touching the process-global
/// slot below; the reader thread reads `want` through [`want`].
pub(crate) struct Slot {
    frame: Option<Frame>,
    last_apply: Option<Instant>,
    /// Only the Windows reader reads this (through [`want`]); off
    /// Windows `update_at` still writes it each frame.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    want: bool,
}

impl Slot {
    const fn new() -> Self {
        Self { frame: None, last_apply: None, want: false }
    }

    /// Only the Windows reader publishes a frame; off Windows this is
    /// called from no live code (tests still drive it directly).
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn publish_at(&mut self, axes: [i16; 6], device: String, at: Instant) {
        self.frame = Some(Frame { axes, at, device });
    }

    /// The device is gone: the slot empties and the frame clock goes
    /// too, so the next report starts a fresh grip. Only the Windows
    /// reader clears it; off Windows tests still drive it directly.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn clear(&mut self) {
        self.frame = None;
        self.last_apply = None;
    }

    /// One frame of 3D mouse motion, if the cap is moving and the
    /// window is focused: the latest report (while it is fresh) moves
    /// the camera by [`mapping::apply`]. `now` is the frame's time,
    /// so a test can step it deterministically. True when the view
    /// moved, so the shell can keep repainting between the reader's
    /// wakes.
    fn update_at(&mut self, state: &mut State, focused: bool, now: Instant) -> bool {
        self.want = state.space_mouse_enabled && focused;
        if !state.space_mouse_enabled || !focused {
            // Drop the frame clock, so resuming after a disabled or
            // unfocused stretch starts with a priming frame, never
            // a jump from a stale timestamp.
            self.last_apply = None;
            return false;
        }
        let Some(frame) = self.frame.as_ref() else { return false };
        let (axes, at) = (frame.axes, frame.at);
        if now.saturating_duration_since(at) > STALE || !mapping::moving(&axes) {
            return false;
        }
        let prev = self.last_apply.replace(now);
        // The first frame of a grip sets the clock; the motion starts
        // with the next one, and a stall or a long rest never jumps
        // the view.
        let Some(prev) = prev else { return false };
        let dt = now.saturating_duration_since(prev);
        if dt.is_zero() || dt > EPISODE_GAP {
            return false;
        }
        mapping::apply(
            &mut state.cam,
            &axes,
            &state.space_mouse_invert,
            state.space_mouse_roll,
            state.space_mouse_speed,
            dt.as_secs_f32(),
        )
    }
}

/// The one process-global slot: the Windows reader publishes into it
/// and the shell reads from it each frame.
static SLOT: Mutex<Slot> = Mutex::new(Slot::new());

/// Whether the reader may wake the loop right now (the switch on and
/// the window focused, as the last `update` saw it). Only the Windows
/// reader calls this; off Windows it has no caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn want() -> bool {
    SLOT.lock().is_ok_and(|slot| slot.want)
}

/// The reader's one word to the view: the latest six axes, now. Only
/// the Windows reader calls this; off Windows it has no caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn publish_frame(axes: [i16; 6], device: String) {
    if let Ok(mut slot) = SLOT.lock() {
        slot.publish_at(axes, device, Instant::now());
    }
}

/// The device is gone: the slot empties and the view keeps still on its
/// last applied state (the reader wakes the loop once for it). Only the
/// Windows reader calls this; off Windows it has no caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn clear_frame() {
    if let Ok(mut slot) = SLOT.lock() {
        slot.clear();
    }
}

/// Start the reader (the windowed shell calls this once, with the event
/// loop's waker). Nothing starts off Windows: the slot stays empty.
pub(crate) fn install(wake: Arc<dyn Fn() + Send + Sync>) {
    #[cfg(target_os = "windows")]
    device::start(wake);
    #[cfg(not(target_os = "windows"))]
    drop(wake);
}

/// Stop the reader thread (the shell's shutdown). The stop flag makes the
/// thread end within one wait slice; it owns its device handles and
/// closes them itself. A wake sent after the loop closes is ignored by
/// `send_event`'s caller, so a late wake does no harm.
pub(crate) fn shutdown() {
    STOP.store(true, Ordering::Relaxed);
}

/// One frame of 3D mouse motion, if the cap is moving and the window is
/// focused: the latest report (while it is fresh) moves the camera by
/// [`mapping::apply`]. True when the view moved, so the shell can keep
/// repainting between the reader's wakes.
pub(crate) fn update(state: &mut State, focused: bool) -> bool {
    let Ok(mut slot) = SLOT.lock() else { return false };
    slot.update_at(state, focused, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::prefs::DEFAULT_SPACE_MOUSE_INVERT;

    /// #6717: a published frame moves the camera only while the switch
    /// is on and the window is focused. The first call after a publish
    /// sets the frame clock (it does not move); the next one moves.
    /// Runs on a local `Slot` with stepped instants, so parallel
    /// `shell_harness()` tests (which call the global `update`) never
    /// see this deflection and this test never touches the globals.
    #[test]
    fn update_moves_only_when_enabled_and_focused() {
        let mut slot = Slot::new();
        let mut state = State::new();
        state.space_mouse_enabled = true;
        state.space_mouse_roll = true;
        state.space_mouse_speed = 1.0;
        state.space_mouse_invert = DEFAULT_SPACE_MOUSE_INVERT;
        let t0 = Instant::now();
        slot.publish_at([350, 0, 0, 0, 0, 0], "test".to_owned(), t0);
        let before = state.cam.target;
        state.space_mouse_enabled = false;
        assert!(!slot.update_at(&mut state, true, t0), "switch off: no motion");
        assert!(!slot.want, "switch off: the reader wakes nothing");
        state.space_mouse_enabled = true;
        assert!(!slot.update_at(&mut state, false, t0), "not focused: no motion");
        assert!(!slot.want, "not focused: the reader wakes nothing");
        assert_eq!(state.cam.target, before, "gated calls move nothing");
        assert!(!slot.update_at(&mut state, true, t0), "first frame sets the clock");
        assert!(slot.want, "enabled and focused: the reader may wake");
        assert!(
            slot.update_at(&mut state, true, t0 + Duration::from_millis(16)),
            "enabled and focused: the view moves"
        );
        assert_ne!(state.cam.target, before, "the pan moved the target");
        // A disabled frame drops the frame clock: resuming starts
        // with a priming frame, not a move from the stale timestamp.
        state.space_mouse_enabled = false;
        assert!(!slot.update_at(&mut state, true, t0 + Duration::from_millis(32)), "switch off again: no motion");
        assert!(slot.last_apply.is_none(), "switch off drops the frame clock");
        state.space_mouse_enabled = true;
        assert!(!slot.update_at(&mut state, true, t0 + Duration::from_millis(32)), "resumed: first frame primes the clock");
        assert!(slot.update_at(&mut state, true, t0 + Duration::from_millis(48)), "resumed: next frame moves");
        // Clearing (device gone) empties the frame and resets the
        // clock: the next call only sets it again.
        slot.clear();
        assert!(!slot.update_at(&mut state, true, t0 + Duration::from_millis(32)), "cleared: no motion");
        assert!(slot.last_apply.is_none(), "clear resets the frame clock");
    }
}
