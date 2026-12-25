//! The setup's Machine page, laid out like the WCS page (#1440, after
//! #739): titled groups - which machine the setup uses, the machine file
//! (library pick plus the overview grid, or the no-machine message) and
//! the load / edit / clear actions as equal buttons filling the pane's
//! width. Setup furniture read live off the world singleton - no mirror to
//! go stale. The overview is exactly what the file stated; a blank is
//! "not stated", never an invented ceiling. The library combo picks a
//! shipped machine BY NAME (`LoadBuiltinMachine`) or one of the user's
//! own files (`UseCatalogueMachine`, #2358), "Load other" reaches
//! any `.mch` through the file law (`LoadMachineDialog`), "Edit" opens the
//! draft editor (`EditMachineDialog`) and "Clear" drops it
//! (`ClearMachine`); the own / document choice is `SetupOwnMachine`. All
//! of them are the undoable commands the page used before; no command or
//! project field is new.
//!
//! Provenance: our own layout over the `layout` form helpers; the facts
//! come from `Machine::rows`; no vendor material.

use egui::{Ui, Vec2};
use solidcraft_ui_kit::{Text, row, text, value_row};

use camcraft_app::machine::library::{MachineEntry, MachineSource};
use camcraft_app::{machine, posting};

use crate::state::{CommandKind, State};

use super::layout::{button, button_sized, group};
use super::setup_pages::{ownership, Mount};
use super::wcs_page::{cell_w, even_row};

/// A button row's height (the WCS page's).
const BUTTON_H: f32 = 24.0;
/// #2105: the page's own vertical rhythm. The shell's item spacing leaves
/// the action row below the visible bottom of a 720 px window: the page
/// draws three titled groups, two radios, two help lines and eight
/// overview rows in a 274 px pane, so its rows sit one px closer.
/// #655: SolidCraft's IBM Plex has a taller line; one px more comes off.
const ROW_GAP: f32 = 1.0;
/// The group titles (the structural twin reads them).
pub(super) const GROUPS: [&str; 3] = ["Which machine", "Machine file", "Change machine"];
/// The one line under "Machine file" saying what the group does.
pub(super) const FILE_HELP: &str = "Choose a library machine with Change..., or load a .mch file.";
/// What the page says with no machine loaded.
pub(super) const NO_MACHINE: &str = "No machine loaded - the checker states, it cannot judge.";

/// The button that opens the Library page (#6570).
pub(super) const CHANGE: &str = "Change...";

/// The page body for setup `ctx` (`None` - the implicit context).
pub(super) fn machine_page(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    // #2105: the page draws its rows at its own rhythm (see ROW_GAP). The
    // shell default leaves the "Change machine" row under the visible
    // bottom of a 720 px window: `pages.rs` takes 40 px of the leaf for
    // the separator and the Close footer, so the page body must fit above
    // it. The rhythm is local to this page: the `ui` here is the page's
    // own, rebuilt with the scroll area in each frame.
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    group(ui, GROUPS[0], None, |ui| ownership(ui, state, ctx, Mount::Machine));
    let (path, m) = machine::of(&state.world);
    let names: Vec<&str> = posting::MACHINES.iter().map(|(n, _)| *n).collect();
    group(ui, GROUPS[1], None, |ui| {
        text(ui, FILE_HELP, Text::Note("machine-file-help"));
        summary_row(ui, state, &path);
        match &m {
            Some(m) => {
                let source = if path.is_empty() {
                    "not stated".to_owned()
                } else {
                    match names.iter().find(|n| path == posting::builtin_path(n)) {
                        Some(n) => format!("Built-in: {n}"),
                        None => path.clone(),
                    }
                };
                super::machine_grid::machine_grid(ui, m, state.units(), &[("Source", source)]);
            }
            None => {
                text(ui, NO_MACHINE, Text::Inline);
            }
        }
    });
    group(ui, GROUPS[2], None, |ui| actions(ui, state, m.is_some()));
}

/// A library entry's words (#2358): a shipped machine by its name; a
/// file by its name and file name, so it cannot pass for a shipped one,
/// and a refused file with the word "refused" (its reasons are rows of
/// the Issues card, #6185).
pub(crate) fn library_label(e: &MachineEntry) -> String {
    let MachineSource::File(p) = &e.source else { return e.name.clone() };
    let file = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    let session = super::machines_pane::session_suffix(&e.source);
    if e.refusals.is_empty() {
        format!("{} ({file}){session}", e.name)
    } else {
        format!("{} ({file}){session} - refused", e.name)
    }
}

/// #6570: the machine in use, as one summary line, and "Change..." that
/// brings the window's Library page to the front. The catalogue, its search
/// and its Refresh are on that page; a pick there is `UseCatalogueMachine`.
fn summary_row(ui: &mut Ui, state: &mut State, path: &str) {
    super::machines_pane::refresh(state);
    let list: &[MachineEntry] = state.machines_pane.list.as_deref().map_or(&[], Vec::as_slice);
    let current = list.iter().find(|e| !path.is_empty() && e.source.mount_path() == path);
    let words = if path.is_empty() { "none".to_owned() } else { current.map_or_else(|| "other".to_owned(), library_label) };
    // The words wrap on their own line, so a long file name never pushes the button away.
    value_row(ui, "Library", &words);
    let mut change = false;
    row(ui, "", |ui| {
        let r = button(ui, CHANGE).on_hover_text("Choose a machine from the library");
        change = super::fields::named(r, CHANGE).clicked();
    });
    if change {
        state.machines_pane.page = super::machines_window::Page::Library;
        super::machines_window::library::show(state);
    }
}

/// Load other / Edit / Clear as equal buttons; with no machine, the one
/// load button. #1431: a refused `.mch` load slot greys with its reason;
/// since #2950 the browser's picker loads one, so nothing is refused, and
/// the browser adds a folder button under the row.
fn actions(ui: &mut Ui, state: &mut State, has_machine: bool) {
    let avail = ui.available_width();
    let why = state.browser_refusal_of(&CommandKind::LoadMachineDialog);
    if has_machine {
        let size = Vec2::new(cell_w(ui, avail, 3), BUTTON_H);
        let clicked = match why {
            None => even_row(ui, &["Load other", "Edit", "Clear"], size),
            Some(why) => {
                let mut hit = None;
                ui.horizontal(|ui| {
                    if crate::browser_files::button_sized(ui, Some(why), "Load other", "", size) {
                        hit = Some(0);
                    }
                    for (i, label) in ["Edit", "Clear"].iter().enumerate() {
                        if button_sized(ui, size, *label).clicked() {
                            hit = Some(i + 1);
                        }
                    }
                });
                hit
            }
        };
        match clicked {
            Some(0) => state.pending.push_back(CommandKind::LoadMachineDialog),
            Some(1) => state.pending.push_back(CommandKind::EditMachineDialog),
            Some(_) => state.pending.push_back(CommandKind::ClearMachine),
            None => {}
        }
    } else {
        let size = Vec2::new(cell_w(ui, avail, 1), BUTTON_H);
        let load = match why {
            None => even_row(ui, &["Load machine (.mch)"], size).is_some(),
            Some(why) => crate::browser_files::button_sized(ui, Some(why), "Load machine (.mch)", "", size),
        };
        if load {
            state.pending.push_back(CommandKind::LoadMachineDialog);
        }
    }
    // #2950: a page has no machine or post folder; the browser picks one.
    if state.browser_build {
        let size = Vec2::new(cell_w(ui, avail, 1), BUTTON_H);
        if crate::browser_files::button_sized(ui, None, LOAD_FOLDER, FOLDER_HELP, size) {
            state.pending.push_back(CommandKind::LoadSetupFolderDialog);
        }
    }
}

/// The browser's folder button (#2950).
pub(crate) const LOAD_FOLDER: &str = "Load folder (.mch, .cps)";
const FOLDER_HELP: &str = "Add every machine and post file of one folder to this session's lists";
