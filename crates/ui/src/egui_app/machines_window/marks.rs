//! #6570: the favourite marks of the machine library: the star cell of a row
//! and the detail card's star button. A mark is a line of the user's
//! preferences (`LibraryPrefs`): clicking one writes the file and queues no
//! command, and the row stays where it is selected.
//! Provenance: our own cell over the SolidCraft kit's icon painter; no
//! HSMWorks material involved.

use egui::Ui;

use super::rows::Row;
use crate::egui_app::layout::button;
use crate::egui_app::library_view::star;
use crate::state::State;

pub(crate) use star::{ADD, REMOVE};

/// The star cell of `r`. Returns whether it was clicked.
pub(super) fn star_cell(ui: &mut Ui, r: &Row) -> bool {
    star::cell(ui, r.index, r.favorite)
}

/// Star or unstar machine `id` and write the preferences.
pub(super) fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_machine(id);
    state.persist_prefs();
}

/// The detail card's star button. Returns the id to toggle, if it was clicked.
pub(super) fn card_button(ui: &mut Ui, state: &State, id: &str) -> Option<String> {
    let words = if state.session_prefs.library.machine_is_favorite(id) { REMOVE } else { ADD };
    button(ui, words).clicked().then(|| id.to_owned())
}
