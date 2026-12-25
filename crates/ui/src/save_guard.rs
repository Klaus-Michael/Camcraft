//! The overwrite guard of the window's Save (#3608): a save to the file that
//! the window opened or last saved asks first when that file on disk
//! changed after the window opened or saved it (a second window, a
//! `git pull`, a colleague on a shared folder, a sync client). Nothing is
//! written before the answer: Save As, Cancel or Overwrite. The stamp test
//! is the app layer's (`project::save_document`, #6881); this module holds the stamp,
//! the held save and the answer. Ephemeral UI state - never on the history.
//!
//! Provenance: our own design, after the usual desktop-editor question for
//! a file that changed outside the editor; no HSMWorks material involved.

use std::path::{Path, PathBuf};

use camcraft_app::project::DiskStamp;

use crate::state::{CommandKind, State};

/// The prompt's three answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteChoice {
    /// Replace the file on disk with the document.
    Overwrite,
    /// Ask for another file (Save As); the file on disk stays.
    SaveAs,
    /// Write nothing; the file on disk stays.
    Cancel,
}

/// What the window knows of the file that it opened or last saved.
#[derive(Debug, Default)]
pub struct SaveGuard {
    /// The disk stamp of that file after the window opened or saved it, or
    /// after an agent's save over it (`mcp_host`).
    pub(crate) stamp: Option<DiskStamp>,
    /// A save held for the prompt: the file that it would replace. While
    /// Some, the shell shows the Overwrite / Save As / Cancel prompt.
    pub(crate) held: Option<PathBuf>,
    /// The user chose Overwrite: the next save of this file goes through,
    /// once.
    confirmed: Option<PathBuf>,
}

/// The file name a prompt or a status line names.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl State {
    /// Whether the user chose Overwrite for this save of `path`: the
    /// answer counts once, for that file only.
    pub(crate) fn overwrite_confirmed(&mut self, path: &Path) -> bool {
        self.save_guard.confirmed.take().as_deref() == Some(path)
    }

    /// The app's save refused `path`: it is the file that the window opened
    /// or last saved, and the file on disk changed after that. The save is
    /// held for the prompt; nothing was written.
    pub(crate) fn hold_changed_save(&mut self, path: PathBuf) {
        self.fail(
            "Save",
            "save refused",
            format!("{}: the file on disk changed after this window opened or saved it - nothing was written", file_name(&path)),
        );
        self.save_guard.held = Some(path);
    }

    /// Resolve the prompt. Each answer goes through the command queue, so
    /// the Save As dialog runs in `State::run`, never mid-frame.
    pub(crate) fn resolve_overwrite(&mut self, choice: OverwriteChoice) {
        let Some(path) = self.save_guard.held.take() else {
            return;
        };
        match choice {
            OverwriteChoice::Overwrite => {
                self.save_guard.confirmed = Some(path.clone());
                self.pending.push_back(CommandKind::SaveProjectFile(path));
            }
            OverwriteChoice::SaveAs => self.pending.push_back(CommandKind::SaveProjectAsDialog),
            OverwriteChoice::Cancel => {
                *self.status = format!(
                    "save cancelled - nothing was written to {}",
                    file_name(&path)
                );
            }
        }
    }
}
