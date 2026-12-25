//! UI plan F2 (#4494, design on #3025): the per-user settings that moved
//! into the Settings window from other places - "Show origin names" (the
//! browser's View door), "Import tool holders" (the tool library's Import…
//! menu) and "Offline only" (the AI Chat). Each one keeps its old setter
//! and its old per-user file, so an older file shows the same value; none
//! is a command (#877). The old places keep a link to the new row.
//!
//! Provenance: our own rows, written from issues #3025 and #4494; our own
//! wording. No vendor material.

use egui::Ui;

use super::settings_window::{self, Section};
use crate::state::State;

/// #1876: the cadmpeg program row of the Tools and import section.
#[cfg(not(target_arch = "wasm32"))]
#[path = "settings_cadmpeg.rs"]
mod cadmpeg;

/// The Graphics row (it was in the browser's View door, #645).
pub(crate) const SHOW_ORIGIN_NAMES: &str = "Show origin names";
/// The Tools and import row (it was in the Import… menu, #889).
pub(crate) const IMPORT_HOLDERS: &str = "Import tool holders";
/// #6721: the Tools and import row that regenerates after a linked change.
pub(crate) const REGENERATE_LINKED: &str = "Regenerate toolpaths when a linked model changes";
/// The AI row (it was in the AI Chat, #1945).
pub(crate) const OFFLINE_ONLY: &str = "Offline only";

/// The links that the old places show in place of the moved rows.
pub(crate) const LINK_ORIGIN_NAMES: &str = "Origin names: in Settings\u{2026}";
pub(crate) const LINK_HOLDERS: &str = "Tool holders: in Settings\u{2026}";
pub(crate) const LINK_OFFLINE: &str = "Offline only: in Settings\u{2026}";

/// A link to one section of the Settings window. True when it was clicked
/// (the window is then open on `section`), so a menu can close.
pub(crate) fn link(ui: &mut Ui, state: &mut State, text: &str, section: Section) -> bool {
    let clicked = ui.link(text).on_hover_text("Open this setting in the Settings window.").clicked();
    if clicked {
        settings_window::open_at(state, section);
    }
    clicked
}

/// The Graphics section's "Show origin names" row, through the browser's
/// old setter (`State::set_gizmo_names`, kept in `view.json`).
pub(crate) fn origin_names_row(ui: &mut Ui, state: &mut State) {
    let help = "Show the name of each origin (for example G54) beside its axes in the view.";
    let mut on = state.show_gizmo_names;
    let changed = solidcraft_ui_kit::checkbox(ui, SHOW_ORIGIN_NAMES, &mut on).on_hover_text(help).changed();
    if changed {
        state.set_gizmo_names(on);
    }
}

/// The Tools and import section: the holders choice of a tool library
/// import (`ImportTools`' `holders` parameter, kept in `prefs.json`), and
/// on the desktop the cadmpeg program of a native CAD import (#1876), and
/// #6721's regenerate after a linked model's change. Restore page defaults
/// imports the holders and turns the regenerate off; an empty cadmpeg
/// field is its default.
pub(crate) fn tools(ui: &mut Ui, state: &mut State) {
    let help = "Take the holder body of each tool from the library file. When clear, tools arrive with their holder cylinder only.";
    let mut on = state.import_tool_holders;
    let changed = solidcraft_ui_kit::checkbox(ui, IMPORT_HOLDERS, &mut on).on_hover_text(help).changed();
    if changed {
        state.set_import_tool_holders(on);
    }
    let help = "When a linked model's file changes and is imported again, regenerate the operations that the change left Stale. It never posts or saves.";
    let mut on = state.regenerate_linked;
    if solidcraft_ui_kit::checkbox(ui, REGENERATE_LINKED, &mut on).on_hover_text(help).changed() {
        set_regenerate_linked(state, on);
    }
    super::settings_planner::row(ui, state);
    super::settings_planner::graph_row(ui, state);
    #[cfg(not(target_arch = "wasm32"))]
    cadmpeg::row(ui, state);
}

/// #6721: keep the regenerate-after-a-linked-change choice (`prefs.json`).
pub(crate) fn set_regenerate_linked(state: &mut State, on: bool) {
    if state.regenerate_linked != on {
        state.regenerate_linked = on;
        state.persist_prefs();
    }
}

/// The AI section: the AI Chat's offline policy (kept in `prefs.json`).
pub(crate) fn ai(ui: &mut Ui, state: &mut State) {
    let help = "The AI Chat uses local models only. It never sends a request to a cloud provider.";
    let mut on = state.ai_chat.offline_only;
    let changed = solidcraft_ui_kit::checkbox(ui, OFFLINE_ONLY, &mut on).on_hover_text(help).changed();
    if changed {
        set_offline_only(state, on);
    }
}

pub(crate) fn set_offline_only(state: &mut State, on: bool) {
    state.ai_chat.offline_only = on;
    state.persist_prefs();
}
