//! The app's part of the application bar (#7030): Save, Undo and Redo, then
//! the persistent document-tab strip after the kit's Home and File controls.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{Rect, Ui, pos2};
use solidcraft_ui_kit::app_bar::ITEM_HEIGHT;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::{self, Tokens};
use crate::state::State;

use super::app_bar_doc::{QUICK, divider, doc_tab, quick_actions};
use super::menu_bar::{MENU_GAP, MENU_PAD};

/// Draw the row from `from` to `right` on the bar `bar`.
pub(super) fn start_row(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>, bar: Rect, from: f32, right: f32) {
    let skin = theme::app_bar(pal);
    let step = ITEM_HEIGHT + 4.0;
    let lead = (MENU_GAP - MENU_PAD).max(0.0) / 2.0;
    let row = |ui: &mut Ui, r: Rect| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child
    };
    let mut x = from;
    divider(ui, pos2(x + lead, bar.center().y), skin.text);
    x += 2.0 * lead + 1.0;
    let slots: Vec<(usize, f32)> = (0..QUICK.len())
        .map(|index| (index, x + ITEM_HEIGHT / 2.0 + step * index as f32))
        .collect();
    quick_actions(ui, state, bar, &slots, icons, skin.text);
    x += step * QUICK.len() as f32;
    if right - x > 0.0 {
        let tabs = Rect::from_min_max(pos2(x, bar.top()), pos2(right, bar.bottom()));
        doc_tab(&mut row(ui, tabs), state, pal);
    }
}
