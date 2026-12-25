//! The hint line under the Display pill (#5231, revD slice 5): the mouse
//! or touch controls in one short line, the live mode while a drag runs, or
//! that a large model is still prepared for the hover (#8736).
//!
//! Provenance: our own viewport furniture, written for the revD mockups of
//! this project; no vendor material consulted.
//!
//! The rect comes from `viewport_layout` (the one placement that the shell
//! and the tests share); this module only paints it and names it for
//! assistive tools. View state only: it reads `State::drag`, writes nothing.

use crate::state::{DragMode, State};

use super::viewport_layout::{Furniture, TOUCH_LEGEND, TRACKPAD_LEGEND, galley};

/// The accessible name of the hint line.
pub(crate) const HINT_LABEL: &str = "Viewport gesture hint";

/// Why the pointer lights nothing up yet. A click does not wait for the
/// worker, but an edge click makes the edges of the model itself.
pub(crate) const PREPARING: &str = "Preparing the model: a click on an edge can take a while";

/// A wait shorter than this is not said.
pub(crate) const PREPARING_AFTER: std::time::Duration = std::time::Duration::from_millis(500);

/// Whether the hover has waited for the model long enough to say so.
fn preparing(state: &State) -> bool {
    state.frame_cache.preparing_since.is_some_and(|since| since.elapsed() >= PREPARING_AFTER)
}

/// Paint the hint line at its placed rect: the controls at rest, the mode
/// word ("orbit", "pan", "zoom") while a drag runs, and one sentence while a
/// large model is prepared for the hover. Nothing when the layout
/// dropped the line (a pane too small for it).
pub(crate) fn paint(ui: &egui::Ui, furn: &Furniture, state: &State, font: &egui::FontId) {
    let Some(r) = furn.placed.legend else {
        return;
    };
    let g = match state.drag {
        Some(DragMode::Orbit) => galley(ui.ctx(), "orbit", font.clone(), f32::INFINITY),
        Some(DragMode::Pan) => galley(ui.ctx(), "pan", font.clone(), f32::INFINITY),
        Some(DragMode::Zoom) => galley(ui.ctx(), "zoom", font.clone(), f32::INFINITY),
        None if preparing(state) => galley(ui.ctx(), PREPARING, font.clone(), f32::INFINITY),
        None if state.touch_navigation => {
            galley(ui.ctx(), "pan + pinch", font.clone(), f32::INFINITY)
        }
        None if ui.input(|input| input.any_touches()) => {
            galley(ui.ctx(), TOUCH_LEGEND, font.clone(), r.width())
        }
        None if state.trackpad_navigation => {
            galley(ui.ctx(), TRACKPAD_LEGEND, font.clone(), r.width())
        }
        None => furn.legend_text.clone(),
    };
    let at = egui::pos2(r.center().x - g.size().x * 0.5, r.max.y - g.size().y);
    // The ink is chosen against the viewport ground, not the panels.
    let ink = super::ground_ink::hint_ink(&super::theme::current());
    ui.painter().galley_with_override_text_color(at, g, ink);
    // Hover only, like the pill's buttons: the viewport keeps its pointer.
    let resp = ui.interact(r, ui.scope_id().with("viewport_hint_line"), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, HINT_LABEL));
}
