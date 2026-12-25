//! #6570 / #6571: the star of a library row: a click target in the row's
//! star cell that takes the pointer but not the keyboard (the row is the one
//! Tab stop; the detail card's button is the keyboard's way to star). The
//! caller writes the preferences; this draws and reports the click.
//! Provenance: our own cell over the SolidCraft kit's icon painter; no
//! HSMWorks material involved.

use egui::{Rect, Sense, Ui, Vec2};
use solidcraft_ui_kit::icons::paint_ink;

/// The star's side. The cell is wider, so the hit target is easy to reach.
const SIDE: f32 = 16.0;
/// A star that is off stands back until the pointer is over it.
const OFF_OPACITY: f32 = 0.45;
/// The words of the star button of a detail card.
pub(crate) const ADD: &str = "Add to favourites";
pub(crate) const REMOVE: &str = "Remove from favourites";

/// The star cell of the row `key`. Returns whether it was clicked.
pub(crate) fn cell(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, favorite: bool) -> bool {
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::splat(SIDE));
    let response = ui.interact(rect.expand(4.0), ui.scope_id().with(("star", key)), Sense::CLICK);
    let hot = response.hovered() || favorite;
    // The ink is the theme's own text colour: the kit's palette pick left the star
    // pale on a light row (seen in the light picture of the selected row).
    let ink = if favorite { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let ink = if hot { ink } else { ink.gamma_multiply(OFF_OPACITY) };
    paint_ink(ui.painter(), rect, if favorite { "star_filled" } else { "star" }, ink);
    response.on_hover_text(if favorite { REMOVE } else { ADD }).clicked()
}
