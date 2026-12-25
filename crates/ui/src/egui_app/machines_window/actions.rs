//! #6570: the footer's left slot of the Machines Library page: New...,
//! Duplicate, Edit machine, Load other... and "Set as default". The three
//! that open a draft wait while a machine file is open in the editor. The
//! default is a mark in the user's preferences: it queues no command.
//! Provenance: our own page over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use egui::{RichText, Ui};

use camcraft_app::machine::draft::MachineDraft;

use super::library::{EDIT, selected};
use super::rows::GROUPS;
use crate::egui_app::layout::{button, button_enabled, kit_menu};
use crate::egui_app::machine_file_editor::MachineFileEditor;
use crate::egui_app::machines_pane::KINDS;
use crate::state::{CommandKind, State};

/// The library's file actions, at the left of the footer: New..., Duplicate,
/// Edit and Load other.... The three that open a draft wait while a machine
/// file is open in the editor.
pub(crate) fn file_actions(ui: &mut Ui, state: &mut State, host: &str) {
    let free = state.machines_pane.editor.is_none();
    let mut open: Option<Result<MachineDraft, String>> = None;
    ui.add_enabled_ui(free, |ui| {
        let r = kit_menu(ui, (host, "new"), "New...", 0.0, |ui| {
            for kind in KINDS {
                let label = GROUPS.iter().find(|(k, _)| *k == Some(kind)).map_or("", |(_, l)| *l);
                if ui.selectable_label(false, label).clicked() {
                    open = Some(Ok(MachineDraft::blank(kind)));
                }
            }
        });
        r.on_hover_text("A new machine file with the keys its kind requires");
    });
    let source = selected(&state.machines_pane).map(|e| e.source.clone());
    let ready = free && source.is_some();
    if button_enabled(ui, ready, "Duplicate")
        .on_hover_text("A new machine file copied from the selected machine")
        .on_disabled_hover_text("Select a machine to copy")
        .clicked()
        && let Some(src) = &source
    {
        open = Some(MachineDraft::from_template(src).map_err(|r| r.to_string()));
    }
    if button_enabled(ui, ready, EDIT)
        .on_hover_text("Edit the selected machine file (a shipped one saves as a copy)")
        .on_disabled_hover_text("Select a machine to edit")
        .clicked()
        && let Some(src) = &source
    {
        open = Some(MachineDraft::open(src).map_err(|r| r.to_string()));
    }
    let load = match state.browser_refusal_of(&CommandKind::LoadMachineDialog) {
        None => button(ui, "Load other...").on_hover_text("Load a machine file (.mch) for the active setup").clicked(),
        Some(why) => button_enabled(ui, false, RichText::new("Load other...")).on_disabled_hover_text(why).clicked(),
    };
    if load {
        state.pending.push_back(CommandKind::LoadMachineDialog);
    }
    let p = &mut state.machines_pane;
    match open {
        Some(Ok(draft)) => {
            p.open_error = None;
            p.editor = Some(MachineFileEditor::new(draft));
        }
        Some(Err(why)) => p.open_error = Some((source.map_or_else(String::new, |s| s.label()), why)),
        None => {}
    }
    set_default(ui, state);
}

/// "Set as default": the selected machine becomes the one the library marks
/// as the default. It stands apart from "Use for": no setup changes.
fn set_default(ui: &mut Ui, state: &mut State) {
    let id = selected(&state.machines_pane).map(|e| e.source.mount_path());
    let already = id.is_some() && state.session_prefs.library.default_machine == id;
    let ready = id.is_some() && !already;
    let hover = "Mark the selected machine as the default of the library";
    let why = if already { "It is the default already" } else { "Select a machine first" };
    if button_enabled(ui, ready, "Set as default").on_hover_text(hover).on_disabled_hover_text(why).clicked() {
        state.session_prefs.library.default_machine = id;
        state.persist_prefs();
    }
}
