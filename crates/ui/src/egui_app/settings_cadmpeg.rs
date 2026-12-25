//! The "cadmpeg program" row of Settings > Tools and import (#1876): the
//! optional path of the external converter that turns a qualified native
//! CAD file into STEP for an import (`ViewPrefs::cadmpeg_path`, #1873).
//! The text is kept when the field is left (Enter or a click elsewhere;
//! Escape drops it, #8224),
//! through `State::set_cadmpeg_path`, which refuses a path the converter
//! could not start, by name. An empty field clears the path: an import
//! then searches PATH. The per-user file is the one record (#5957: written
//! on Apply or OK); the text being typed is the window's draft in `State`
//! (`PrefsHold::cadmpeg_draft`). Desktop only: a browser
//! cannot start a program.
//!
//! Provenance: our own row, specced from issue #1876; our own wording.
//! No vendor material.

use egui::Ui;

use crate::state::State;

/// The row's label and the field's accessible name.
pub(crate) const CADMPEG_PATH: &str = "cadmpeg program";

/// The field's hover text.
const HELP: &str = "The full path of the cadmpeg program that converts a native CAD file to STEP for an import. \
Leave it empty to search PATH.";

/// Draw the row, and keep a changed path when the field is left.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    crate::egui_app::settings_rows::block(ui, CADMPEG_PATH, Some(HELP), |ui| field(ui, state));
}

fn field(ui: &mut Ui, state: &mut State) {
    let stored = state.cadmpeg_path().unwrap_or_default();
    // #5957: the text being typed is the window's draft (in `State`): it
    // is kept when the field is left, the page changes, or OK / Apply is
    // pressed, and it goes with the window on Cancel.
    let mut text = state.prefs_hold.cadmpeg_draft.clone().unwrap_or_else(|| stored.clone());
    let (_, r) = solidcraft_ui_kit::named_control(ui, CADMPEG_PATH, |ui| solidcraft_ui_kit::text_field_reserving(ui, &mut text, "", 0.0));
    // The window sends typing to its search, and Esc to Cancel, unless a
    // field that holds the keys says so.
    state.prefs_hold.keys = r.has_focus();
    state.prefs_hold.keys_drawn = true;
    if r.has_focus() {
        solidcraft_ui_kit::settings_search::note_key_sink(ui.ctx());
        state.prefs_hold.cadmpeg_draft = Some(text);
    } else if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        // #8224: Escape drops the typed text; the field shows the kept path.
        state.prefs_hold.cadmpeg_draft = None;
    } else if r.lost_focus() {
        state.prefs_hold.cadmpeg_draft = Some(text);
        // A refused text is named, and the field shows the kept path again.
        let _ = state.commit_cadmpeg_draft();
    }
}
