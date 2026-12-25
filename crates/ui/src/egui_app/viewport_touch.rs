//! Direct-touch viewport navigation over the camera's existing pan and
//! cursor-dolly laws.
//! Provenance: CamCraft's own viewport gestures over egui's multi-touch
//! input.

use egui::{InputState, MultiTouchInfo, Rect};

use crate::state::State;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Frame {
    /// This frame belongs to touch navigation, including the frame that
    /// ends the last touch and must not become a mouse release/pick.
    pub active: bool,
    /// This frame promoted an ordinary one-finger press into multitouch.
    pub started: bool,
}

/// True when this frame carries direct touchscreen input, including an
/// end event that no longer leaves a finger in egui's active-touch set.
pub(crate) fn owns_input(input: &InputState) -> bool {
    input.any_touches()
        || input
            .raw
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Touch { .. }))
}

/// Apply the two-finger gesture for this frame. `can_start` is true only
/// when the gesture midpoint is in the viewport and outside its HUD.
pub(crate) fn update(
    state: &mut State,
    touch: Option<MultiTouchInfo>,
    any_touches: bool,
    can_start: bool,
    viewport: Rect,
) -> Frame {
    let started = touch.is_some() && !state.touch_navigation && can_start;
    if started {
        state.touch_navigation = true;
        state.drag = None;
        state.pick_box = None;
        state.hover = None;
        state.hover_mesh = None;
    }

    let active = state.touch_navigation;
    if active && let Some(touch) = touch {
        let pan = touch.translation_delta;
        if pan.x.is_finite() && pan.y.is_finite() {
            state.cam.pan(pan.x, pan.y);
        }

        let zoom = touch.zoom_delta;
        let width = viewport.width();
        let height = viewport.height();
        if width > 1.0
            && height > 1.0
            && zoom.is_finite()
            && zoom > 1e-3
            && (zoom - 1.0).abs() > 1e-4
        {
            let ndc = [
                (touch.center_pos.x - viewport.left()) / width * 2.0 - 1.0,
                1.0 - (touch.center_pos.y - viewport.top()) / height * 2.0,
            ];
            // Camera::zoom's factor is `1 - steps * 0.1`. Map the pinch
            // ratio `zoom` to the matching distance factor `1 / zoom`.
            let steps = 10.0 * (1.0 - 1.0 / zoom);
            super::nav_input::wheel::zoom_at(state, ndc, f64::from(width / height), steps, false);
        }
    }

    if !any_touches {
        state.touch_navigation = false;
    }
    Frame { active, started }
}
