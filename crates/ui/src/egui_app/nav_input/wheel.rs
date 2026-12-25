//! #7558: the mouse wheel and zoom law of the 3D view. The wheel reads its
//! steps here (smooth or one notch per frame, Ctrl+wheel left to the pinch
//! path), and every zoom (wheel, trackpad pinch, touch pinch) applies its
//! steps here with the person's reverse and cursor settings. The wheel
//! speed applies to the wheel only.
//!
//! Provenance: our own design (docs/decisions/7558-wheel-and-key-moves.md). No vendor material consulted.

use camcraft_app::prefs::{WheelPrefs, clamp_wheel_speed};

use crate::state::State;

/// This frame's wheel steps, in lines: `smooth_dy` is egui's smoothed
/// wheel delta in pixels (used when smooth zoom is on). With smooth zoom
/// off, the raw line events of this frame are summed, except a wheel turn
/// with Ctrl or Cmd held, which the pinch path zooms already. The test is
/// egui's own zoom test, which takes Ctrl on macOS too.
/// Non-finite input gives 0.
pub(crate) fn wheel_steps(ctx: &egui::Context, wheel: &WheelPrefs, smooth_dy: f32, line_px: f32) -> f32 {
    let steps = if wheel.smooth_wheel_zoom {
        smooth_dy / line_px
    } else {
        ctx.input(|i| {
            i.raw
                .events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page,
                        delta,
                        modifiers,
                        ..
                    } if !modifiers.matches_any(egui::Modifiers::COMMAND) => delta.y,
                    _ => 0.0,
                })
                .sum::<f32>()
        })
    };
    if steps.is_finite() { steps } else { 0.0 }
}

/// Zoom the camera by `steps` at the NDC point `ndc`. The reverse setting
/// flips the sign for every input. `wheel` is true for the wheel only: its
/// speed multiplies the steps. Zoom to the cursor on dollies about the
/// point; off, the zoom is about the view centre.
pub(crate) fn zoom_at(state: &mut State, ndc: [f32; 2], aspect: f64, steps: f32, wheel: bool) {
    let sign = if state.wheel.zoom_reverse { -1.0 } else { 1.0 };
    let speed = if wheel { clamp_wheel_speed(state.wheel.wheel_zoom_speed) } else { 1.0 };
    let steps = sign * speed * steps;
    if state.wheel.zoom_to_cursor {
        state.cam.dolly_cursor(ndc, aspect, steps);
    } else {
        state.cam.zoom(steps);
    }
}
