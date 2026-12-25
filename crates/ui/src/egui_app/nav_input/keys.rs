//! #7558: the arrow keys turn the 3D view and PageUp/PageDown zoom it. The
//! keys act only with the pointer over the view, no widget focused and no
//! popup open. A playing simulation keeps the arrows; an open simulation
//! keeps PageUp and PageDown. The keys are read, never consumed.
//!
//! Provenance: our own design (docs/decisions/7558-wheel-and-key-moves.md). No vendor material consulted.

use std::f32::consts::{FRAC_PI_2, PI};

use egui::{Key, Modifiers};

use crate::state::State;

/// `Camera::orbit` turns 0.01 rad for each pixel of drag (viewport/camera.rs).
const ORBIT_RAD_PER_PX: f32 = 0.01;
/// One arrow turns 15 degrees, and Shift with an arrow a quarter turn.
const ARROW_STEP: f32 = PI / 12.0;
const SHIFT_ARROW_STEP: f32 = FRAC_PI_2;
/// `Camera::zoom` scales dist by `1 - steps * 0.1`: 2.0 steps give 0.8 and
/// -2.5 steps give 1.25 (dist x 0.8 zooms in, x 1.25 zooms out).
const PAGE_ZOOM_IN_STEPS: f32 = 2.0;
const PAGE_ZOOM_OUT_STEPS: f32 = -2.5;

/// Once a frame, from the viewport. `over_view` is the pointer over the 3D view.
pub(crate) fn update(ui: &egui::Ui, state: &mut State, over_view: bool) {
    // A popup (egui's) or a menu of the view (the Display menu) keeps the keys.
    if !over_view || ui.memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(ui.ctx()) || state.display_menu_open {
        return;
    }
    // egui-winit sends every key event with repeat: false, and egui sets repeat
    // for a key that is already down. So read the processed list (i.events),
    // where a key repeat is marked and only the first press counts.
    let presses: Vec<(Key, Modifiers)> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    let playing = state.sim.as_ref().is_some_and(|s| s.playing);
    let open = state.sim.is_some();
    let mut moved = false;
    for (key, m) in presses {
        if m.ctrl || m.alt || m.command {
            continue;
        }
        let step = if m.shift { SHIFT_ARROW_STEP } else { ARROW_STEP };
        // An arrow moves the view the way it points: the same camera as an orbit drag.
        let turn = match key {
            Key::ArrowLeft if !playing => Some((step, 0.0)),
            Key::ArrowRight if !playing => Some((-step, 0.0)),
            Key::ArrowUp if !playing => Some((0.0, step)),
            Key::ArrowDown if !playing => Some((0.0, -step)),
            _ => None,
        };
        if let Some((dx, dy)) = turn {
            state.cam.orbit(dx / ORBIT_RAD_PER_PX, dy / ORBIT_RAD_PER_PX);
            moved = true;
        }
        if !open {
            // PageUp and PageDown have one step, with or without Shift (#7558 Decision 5).
            match key {
                Key::PageUp => state.cam.zoom(PAGE_ZOOM_IN_STEPS),
                Key::PageDown => state.cam.zoom(PAGE_ZOOM_OUT_STEPS),
                _ => continue,
            }
            moved = true;
        }
    }
    if moved {
        ui.ctx().request_repaint();
    }
}
