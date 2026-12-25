//! Opening a project and the window title (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    pub(crate) fn open_project_path(&mut self, path: PathBuf) -> bool {
        if let Some(id) = self.document_for_path(&path) {
            let cancelled = id != self.document_id() && self.post_jobs.busy() && self.post_jobs.stop();
            if self.activate_document(id) {
                self.clear_reason("Open");
                *self.status = if cancelled {
                    format!("project is already open: {} (post cancelled)", path.display())
                } else {
                    format!("project is already open: {}", path.display())
                };
            }
            return false;
        }
        // #6881: the app's one open reads in isolation and stamps the file
        // before the read (#3608: a write during the load asks at the next
        // Save); installing it sets the file and the stamp.
        match project::load_document_path(&path) {
            Ok(loaded) => {
                let notes = loaded.notes().to_vec();
                if !self.adopt_loaded_document(loaded) {
                    return false;
                }
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
                // The loaded document is the new clean point (#107).
                self.history.mark_clean();
                self.doc_version += 1;
                // #342: what a migration changed is said, never silent.
                *self.status = if notes.is_empty() {
                    format!("opened {}", path.display())
                } else {
                    format!("opened {} - {}", path.display(), notes.join("; "))
                };
                true
            }
            Err(err) => {
                self.fail("Open", "open failed", format!("{}: {err}", path.display()));
                false
            }
        }
    }

    /// Install a fully loaded replacement (disk, browser bytes #1613, or
    /// New's blank #6880): the window's state retires here; the app's one
    /// open (`install_document`, #6881) swaps the document, clears the
    /// history and sets the file, its read-only flag and its stamp. User
    /// preferences belong to the session (#6893), not to either document.
    pub(super) fn reset_for_open(&mut self, loaded: project::LoadedDocument) {
        self.guided_tool = None;
        self.reset_document_work();
        self.setups_ui.guide = None;
        self.hidden_stocks.clear();
        self.hidden_offsets.clear();
        self.shown_setups.clear();
        self.post_view = None; // the old document's program is not this one's
        self.post_refusal = None; self.clear_reasons(); // nor its refused post
        self.program_sim = None; // and neither is its stock verdict
        self.field_view = None; // nor its traced stock
        self.field_play = None; // nor its playback
        self.stock_mesh.clear(); // nor the mesh extracted from it
        self.machine_editor = None; // nor a draft over its machine's numbers
        self.post_dialog = None;
        self.post_window = None; // nor a window for a setup of the old document
        self.post_last_dir = None; self.post_last_name = None;
        self.rename_draft = None;
        self.operation_clipboard = None; // #8880: nor the places of its operation
        self.selection.clear(); self.selection_undo = None; // #6894: ids do not cross worlds
        self.live_approval.new_document(); // #7033: no approval of the old document applies
        self.hole_scan = HoleScan::default();
        self.reset_model_group_view();
        self.browser = solidcraft_ui_kit::browser::BrowserState::default();
        // #3608: a held Save of the old document is dropped; the open sets
        // the new stamp.
        self.save_guard = crate::save_guard::SaveGuard::default();
        project::install_document(self.document_slots(), loaded);
        // A later command in the same drain must see the session planner.
        self.sync_planner_choice();
        self.forget_closed_document();
        self.note_install();
        // #1997: the orbit pivot is the new document's part and stock, never
        // the old document's target (the envelope is not in the bounds).
        self.frame_all();
    }

    /// The window's document, lent to the app's open and save (#6881).
    pub(crate) fn document_slots(&mut self) -> project::DocumentSlots<'_> {
        project::DocumentSlots {
            world: &mut self.world,
            history: &mut self.history,
            path: &mut self.project_path,
            read_only: &mut self.project_read_only,
            stamp: &mut self.save_guard.stamp,
        }
    }

    #[must_use]
    pub fn window_title(&self) -> String {
        let filename = self.project_path.as_ref().and_then(|path| path.file_name());
        // A leading '*' while the document has unsaved changes (#107).
        let mark = if self.history.is_dirty() { "*" } else { "" };
        // #3609: a project open read-only says so.
        let read_only = if self.project_read_only { " (read-only)" } else { "" };
        match filename {
            Some(name) => format!("{mark}CamCraft - {}{read_only}", name.to_string_lossy()),
            None => format!("{mark}CamCraft - Untitled"),
        }
    }
}
