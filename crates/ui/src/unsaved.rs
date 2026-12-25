//! The unsaved-changes guard (#107): Close and Quit over a document with
//! unsaved changes are held until the user answers Save / Don't Save /
//! Cancel. New and Open keep the current document in another tab. The flag belongs to the app layer
//! (`History::is_dirty` - the history position against the last save or
//! load); this module only holds the action and resolves the answer.
//!
//! Provenance: our own design, specced from common desktop-editor
//! save-on-close behavior; no HSMWorks material involved.

use crate::state::{CommandKind, State};

/// The prompt's three answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsavedChoice {
    /// Save (asking for a path if the document has none), then go on.
    Save,
    /// Discard the unsaved changes and go on.
    DontSave,
    /// Keep the document open; the held action is dropped.
    Cancel,
}

/// The user-facing actions that can close or discard the current document.
/// The `*File` arms stay unguarded: they are the scripted/headless paths.
fn discards_document(action: &CommandKind) -> bool {
    matches!(action, CommandKind::CloseDocument(_) | CommandKind::Quit)
}

/// What the prompt says the held action is about to do.
#[must_use]
pub fn held_verb(action: &CommandKind) -> &'static str {
    match action {
        CommandKind::CloseDocument(_) => "closing this document",
        _ => "closing",
    }
}

impl State {
    /// Let `action` through, or hold it for the prompt when it would
    /// discard unsaved changes. A second request while the prompt is up
    /// keeps the first one (a double click on the window X asks once).
    pub(crate) fn hold_if_unsaved(&mut self, action: CommandKind) -> Option<CommandKind> {
        if self.discard_confirmed || !discards_document(&action) || !self.history.is_dirty() {
            return Some(action);
        }
        if self.unsaved_prompt.is_none() {
            self.unsaved_prompt = Some(action);
        }
        *self.status = String::from("unsaved changes");
        None
    }

    /// Resolve the prompt. A save that fails or is cancelled keeps the
    /// document (and the app) open; the status line says why.
    pub(crate) fn resolve_unsaved(&mut self, choice: UnsavedChoice) {
        self.resolve_unsaved_with(choice, Self::save_target);
    }

    pub(crate) fn resolve_unsaved_with(
        &mut self,
        choice: UnsavedChoice,
        save_target: impl FnOnce(&mut Self) -> Option<std::path::PathBuf>,
    ) {
        let Some(action) = self.unsaved_prompt.take() else {
            return;
        };
        match choice {
            UnsavedChoice::Cancel => {
                *self.status = String::from("cancelled - the document stays open");
                self.cancel_document_quit();
            }
            UnsavedChoice::DontSave => {
                if matches!(action, CommandKind::Quit) {
                    self.approve_current_document_quit();
                }
                self.run_confirmed(action);
            }
            UnsavedChoice::Save if self.browser_build => {
                // #1431: the browser's Save is a download.
                if self.download_project(false) {
                    self.run_confirmed(action);
                } else {
                    self.status.push_str(" - the document stays open");
                    if matches!(action, CommandKind::Quit) {
                        self.cancel_document_quit();
                    }
                }
            }
            UnsavedChoice::Save => {
                let Some(path) = save_target(self) else {
                    *self.status = String::from("save cancelled - the document stays open");
                    if matches!(action, CommandKind::Quit) {
                        self.cancel_document_quit();
                    }
                    return;
                };
                self.save_project_path(path);
                if self.history.is_dirty() {
                    // save_project_path left "save failed: ..." on the
                    // status line; nothing is discarded.
                    self.status.push_str(" - the document stays open");
                    if matches!(action, CommandKind::Quit) {
                        self.cancel_document_quit();
                    }
                    return;
                }
                self.run_confirmed(action);
            }
        }
    }

    /// Run a held action past the guard, once.
    fn run_confirmed(&mut self, action: CommandKind) {
        self.discard_confirmed = true;
        self.run(action);
        self.discard_confirmed = false;
    }
}
