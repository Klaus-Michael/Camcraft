//! The machine type button is a preference (flow v2 4.2a, D32, slice 43c):
//! "Show machine type on the ribbon" in Settings > Appearance, off by
//! default and kept with the user's preferences, never in the document. On,
//! the button stands at the left of the ribbon and names the machine kind of
//! the active setup, which follows the selection (slice 43); its list
//! changes that setup's machine through the same command and question as
//! before.
//! Provenance: our own design notes (flow v2 4.2a); no outside source.

use egui::Ui;

use crate::state::State;

/// The words of the Settings row.
pub(crate) const SHOW_MACHINE_TYPE: &str = "Show machine type on the ribbon";

/// The caption of the button for the active setup's machine kind, or `None`
/// when the preference is off (the list is then closed too).
pub(super) fn caption(state: &mut State) -> Option<&'static str> {
    if !state.session_prefs.library.show_machine_type {
        state.ribbon_view.mode_open = false;
        return None;
    }
    let current = camcraft_app::machine::kind_of(&state.world);
    Some(camcraft_app::machine_modes::mode_row(current).map_or("Machine", |(_, c, _)| c))
}

/// The Settings row: the check box of the preference.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    let mut on = state.session_prefs.library.show_machine_type;
    let changed = solidcraft_ui_kit::checkbox(ui, SHOW_MACHINE_TYPE, &mut on)
        .on_hover_text("A button at the left of the ribbon names the machine type of the active setup and changes its machine")
        .changed();
    if changed {
        state.session_prefs.library.show_machine_type = on;
        state.persist_prefs();
    }
}

/// D32: off by default, the ribbon has no machine type button; on, it has.
/// Gate map: covers ui::egui_app::panes::mode_pref.
#[cfg(test)]
mod tests {
    use super::caption;
    use crate::state::State;

    #[test]
    fn the_machine_type_button_is_off_by_default_and_shows_the_active_kind() {
        let mut state = State::new();
        state.session_prefs.library.show_machine_type = false;
        state.ribbon_view.mode_open = true;
        assert_eq!(caption(&mut state), None);
        assert!(!state.ribbon_view.mode_open, "no list without its button");
        state.session_prefs.library.show_machine_type = true;
        assert_eq!(caption(&mut state), Some("Milling"));
        assert!(!camcraft_app::prefs::LibraryPrefs::default().show_machine_type, "off by default");
    }
}
