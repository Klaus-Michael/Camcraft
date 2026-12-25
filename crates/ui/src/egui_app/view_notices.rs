//! #5955: what the shell tells over the view, on SolidCraft's kit. At the
//! top centre, the progress card: one kit `progress_action` row for a
//! running generation and one for a running import, each with its Cancel.
//! Along the bottom, the card of a post that is checked (#7054).
//! At the bottom right, the kit toasts in one column: a refused post (no
//! lifetime, no close), the status message (a few seconds, or until closed
//! when it is a refusal) and an available update. The status strip keeps
//! its chips and doors. The viewport takes no press on a notice: the
//! notices' rects of the last frame are kept, and `covers` reads them.
//! Provenance: our own glue over the SolidCraft kit's public toast and
//! `progress_action`; no HSMWorks material.

use egui::{Id, Pos2, Rect, Ui};

use crate::state::State;

pub(super) mod post_card;
mod progress_card;
mod toasts;

#[cfg(test)]
pub(super) use progress_card::{CANCEL, CANCEL_IMPORT};
#[cfg(test)]
pub(super) use toasts::{DETAILS, RELEASE_NOTES, STATUS_CHARS, STATUS_SECONDS};

/// The gap between the toasts and the view's bottom furniture.
const GAP: f32 = 8.0;

fn rects_id() -> Id {
    Id::unique("view-notices-rects")
}

/// Does a notice of the last frame cover `pos`? The viewport's pointer
/// law reads it before it arms a pick or a drag.
pub(super) fn covers(ctx: &egui::Context, pos: Pos2) -> bool {
    ctx.data(|d| d.get_temp::<Vec<Rect>>(rects_id())).is_some_and(|rects| rects.iter().any(|r| r.contains(pos)))
}

/// Paint the notices over `view`; the toasts stay above the view's bottom
/// bar (the HUD's rect, else the default bar of `tools` toolbar buttons).
pub(super) fn paint(ui: &mut Ui, view: Rect, hud_bar: Option<Rect>, tools: usize, state: &mut State) {
    let free_bottom = hud_bar.unwrap_or_else(|| super::viewport_bar::bar_rect_for(view, tools)).top();
    let _span = crate::frame_cost::span("ui/view_notices");
    let mut rects = Vec::new();
    rects.extend(progress_card::paint(ui, view, state));
    let bottom = if free_bottom.is_finite() { free_bottom.clamp(view.top(), view.bottom()) } else { view.bottom() };
    let mut free = Rect::from_min_max(view.min, egui::pos2(view.right(), bottom - GAP)).shrink2(egui::vec2(GAP, 0.0));
    // The post's card is along the bottom; the toasts go above it.
    if let Some(card) = post_card::paint(ui, free, state) {
        free.max.y = card.top() - GAP;
        rects.push(card);
    }
    rects.extend(toasts::paint(ui, free, state));
    ui.ctx().data_mut(|d| d.insert_temp(rects_id(), rects));
}
