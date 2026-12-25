//! #5955 (was #2257's `gen_overlay`): the progress card at the top centre
//! of the view while work runs - the kit's `progress_action` row (name,
//! meter, Cancel) for the running generation (#4444: the meter fills to
//! the job's percentage when its generator announced a step count, else
//! it stays empty and the words say the step count), and one for the
//! running import (the owner's feedback of 7 Dec 2026: a long import shows
//! its progress and a Cancel that changes nothing in the document). View
//! state only: it reads `State::gen_progress` and `State::import_progress`
//! and starts no work; the shell repaints on a timer while a job runs.
//! Provenance: our own glue over the SolidCraft kit's public
//! `progress_action` and toast surface; no HSMWorks material.

use egui::{Rect, Ui, pos2};
use solidcraft_ui_kit::{Container, Surface, frame::Side, progress_action};

use crate::gen_worker::overlay_text;
use crate::state::State;

/// The generation's Cancel label (also what the behaviour tests read).
pub(crate) const CANCEL: &str = "Cancel generation";
/// The import's Cancel label.
pub(crate) const CANCEL_IMPORT: &str = "Cancel import";
/// The card's widest.
const MAX_WIDTH: f32 = 600.0;
/// The view's margin around the card.
const PAD: f32 = 12.0;
/// The card's narrowest: its name, a short meter and Cancel. In a view
/// narrower than this the card reaches over the panels beside it, so its
/// Cancel is never lost.
const MIN_WIDTH: f32 = 280.0;
/// The room kept below the card's top inside the window.
const MIN_HEIGHT: f32 = 60.0;

/// A card's width over `view`, inside the window.
pub(super) fn card_width(view: Rect, screen: Rect) -> f32 {
    (view.width() - 2.0 * PAD).clamp(MIN_WIDTH, MAX_WIDTH).min(screen.width())
}

/// The kit's toast surface; a card's text sits inside its edge.
pub(super) fn card_frame(ui: &Ui) -> egui::Frame {
    let t = solidcraft_theme::Tokens::get();
    Container::new(ui.ctx(), Surface::Toast).frame(ui.ctx(), t.panel, Side::Left).inner_margin(egui::Margin::symmetric(12, 6))
}

/// Paint the card at the top centre of `view`, if work runs, and return
/// its rect. However small the view, the card and its Cancel show: it is
/// kept inside the window.
pub(super) fn paint(ui: &mut Ui, view: Rect, state: &mut State) -> Option<Rect> {
    let generation = state.gen_progress();
    let import = state.import_progress();
    if generation.is_none() && import.is_none() {
        return None;
    }
    let screen = ui.ctx().content_rect();
    if !view.is_finite() || !screen.is_finite() {
        return None;
    }
    let width = card_width(view, screen);
    let left = (view.center().x - width * 0.5).clamp(screen.left(), (screen.right() - width).max(screen.left()));
    let top = (view.top() + PAD).clamp(screen.top(), (screen.bottom() - MIN_HEIGHT).max(screen.top()));
    let frame = card_frame(ui);
    let inner = (width - frame.total_margin().sum().x).max(0.0);
    let (mut stop_generation, mut stop_import) = (false, false);
    // Its own layer over the shell: in a view narrower than the card, it
    // reaches over the panels beside the view, and its Cancel stays live.
    let shown = egui::Area::new(egui::Id::unique("view-progress-card"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, top))
        .show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner);
                if let Some(p) = &generation {
                    let fraction = p.percent.map_or(0.0, |pc| f32::from(pc.min(100)) / 100.0);
                    stop_generation = progress_action(ui, "generation", &overlay_text(p), "", fraction, CANCEL).clicked();
                }
                if let Some(row) = &import {
                    // A queued import waits while a cancelled one stops.
                    let status = if row.waiting { "waiting".to_owned() } else { format!("{:.0} s", row.secs.max(0.0)) };
                    stop_import = progress_action(ui, "import", &format!("Importing {}", row.file), &status, 0.0, CANCEL_IMPORT).clicked();
                }
            });
        });
    if stop_generation {
        state.cancel_generation();
    }
    if stop_import {
        state.cancel_import();
    }
    Some(shown.response.rect)
}
