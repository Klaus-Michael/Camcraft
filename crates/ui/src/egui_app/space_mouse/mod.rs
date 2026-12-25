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
//! attribution in [`device`]. The wiring and the axis mapping are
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
/// Whether the reader may wake the loop: `update` sets it from the
/// switch and the focus each frame, so a cap held over with the 3D
/// mouse off, or in another window, wakes nothing.
pub(super) static WANT: AtomicBool = AtomicBool::new(false);
/// The latest report (empty: no device, or the device is gone).
static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
/// When the view last moved by the cap: the frame gap of the next
/// application.
static LAST_APPLY: Mutex<Option<Instant>> = Mutex::new(None);

/// The reader's one word to the view: the latest six axes, now. Only
/// the Windows reader calls this; off Windows it has no caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn publish_frame(axes: [i16; 6], device: String) {
    if let Ok(mut slot) = FRAME.lock() {
        *slot = Some(Frame { axes, at: Instant::now(), device });
    }
}

/// The device is gone: the slot empties and the view keeps still on its
/// last applied state (the reader wakes the loop once for it). Only the
/// Windows reader calls this; off Windows it has no caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn clear_frame() {
    if let Ok(mut slot) = FRAME.lock() {
        *slot = None;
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
    WANT.store(state.space_mouse_enabled && focused, Ordering::Relaxed);
    if !state.space_mouse_enabled || !focused {
        return false;
    }
    let latest = match FRAME.lock() {
        Ok(slot) => slot.as_ref().map(|f| (f.axes, f.at)),
        Err(_) => return false,
    };
    let Some((axes, at)) = latest else { return false };
    if at.elapsed() > STALE || !mapping::moving(&axes) {
        return false;
    }
    let now = Instant::now();
    let prev = match LAST_APPLY.lock() {
        Ok(mut slot) => slot.replace(now),
        Err(_) => return false,
    };
    // The first frame of a grip sets the clock; the motion starts with
    // the next one, and a stall or a long rest never jumps the view.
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

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::prefs::DEFAULT_SPACE_MOUSE_INVERT;

    /// #6717: a published frame moves the camera only while the switch
    /// is on and the window is focused. The first call after a publish
    /// sets the frame clock (it does not move); the next one moves.
    #[test]
    fn update_moves_only_when_enabled_and_focused() {
        clear_frame();
        let mut state = State::new();
        state.space_mouse_enabled = true;
        state.space_mouse_roll = true;
        state.space_mouse_speed = 1.0;
        state.space_mouse_invert = DEFAULT_SPACE_MOUSE_INVERT;
        let axes = [350, 0, 0, 0, 0, 0];
        publish_frame(axes, "test".to_owned());
        let before = state.cam.target;
        state.space_mouse_enabled = false;
        assert!(!update(&mut state, true), "switch off: no motion");
        assert!(!WANT.load(Ordering::Relaxed), "switch off: the reader wakes nothing");
        state.space_mouse_enabled = true;
        assert!(!update(&mut state, false), "not focused: no motion");
        assert!(!WANT.load(Ordering::Relaxed), "not focused: the reader wakes nothing");
        assert_eq!(state.cam.target, before, "gated calls move nothing");
        assert!(!update(&mut state, true), "first frame sets the clock");
        let mut moved = false;
        for _ in 0..50 {
            if update(&mut state, true) {
                moved = true;
                break;
            }
        }
        assert!(moved, "enabled and focused: the view moves");
        assert!(WANT.load(Ordering::Relaxed), "enabled and focused: the reader may wake");
        assert_ne!(state.cam.target, before, "the pan moved the target");
        clear_frame();
    }
}
