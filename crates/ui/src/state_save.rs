//! The project save on the State: File > Save and Save As write the document
//! to a path through the app's one save (`project::save_document`, #6881):
//! the read-only refusal (#3609), the changed-on-disk guard (#3608) and the
//! relative model link rebase (#3691). Moved out of
//! `state.rs` to keep that file within its size budget (#5335).
//! Provenance: our own design and code.

use std::path::PathBuf;

use camcraft_app::project;

use super::State;

impl State {
    pub(crate) fn save_project_path(&mut self, path: PathBuf) {
        // #7030: a path that another open document holds is not saved over.
        if self.document_for_path(&path).is_some_and(|id| id != self.document_id()) {
            self.fail("Save", "save refused", format!("{} is open in another document", path.display()));
            return;
        }
        // #6881: the app's one save holds the read-only refusal (#3609), the
        // changed-on-disk guard (#3608), the link rebase (#3691), the clean
        // mark (#107) and the new stamp; the window keeps its prompt.
        let overwrite = self.overwrite_confirmed(&path);
        match project::save_document(self.document_slots(), &path, overwrite) {
            Ok(project::Saved { rebased }) => {
                if rebased > 0 {
                    self.doc_version += 1;
                }
                self.clear_reason("Save");
                *self.status = match rebased {
                    0 => format!("saved {}", path.display()),
                    n => format!("saved {} - {n} relative model link(s) written again for the new folder", path.display()),
                };
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
            }
            Err(project::SaveError::ReadOnly(why)) => self.fail("Save", "save refused", format!("{why} (File > Save As)")),
            Err(project::SaveError::ChangedOnDisk(_)) => self.hold_changed_save(path),
            Err(err) => self.fail("Save", "save failed", err.to_string()),
        }
    }
}
