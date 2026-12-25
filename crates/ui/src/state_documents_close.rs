//! Close and Quit over move-only document slots.
//! Provenance: CamCraft's own unsaved guard and post-job lifecycle; no third-party implementation.

use super::{DocumentId, State};
use crate::state::CommandKind;

impl State {
    pub(crate) fn request_close_document(&mut self, id: DocumentId) {
        self.request_close_document_inner(id, true);
    }

    pub(crate) fn request_close_document_from_mcp(&mut self, id: DocumentId) {
        self.request_close_document_inner(id, false);
    }

    fn request_close_document_inner(&mut self, id: DocumentId, pump_mcp: bool) {
        if self.documents.quitting {
            *self.status = String::from("finish or cancel the quit question first");
            return;
        }
        if self.refuse_document_post() || !self.activate_document_inner(id, pump_mcp) {
            return;
        }
        if self.document_work_busy() {
            *self.status = String::from("document close refused: finish or cancel the running work first");
            return;
        }
        if self.history.is_dirty() && !self.discard_confirmed {
            if self.unsaved_prompt.is_none() {
                self.unsaved_prompt = Some(CommandKind::CloseDocument(id));
            }
            *self.status = String::from("unsaved changes");
            return;
        }
        self.close_active_document();
    }

    pub(crate) fn request_quit_documents(&mut self) {
        if (self.unsaved_prompt.is_some() || self.mode_prompt.is_some()) && !self.documents.quitting {
            *self.status = String::from("finish the current question before quitting");
            return;
        }
        if !self.documents.quitting {
            self.documents.quitting = true;
            self.documents.quit_approved.clear();
        }
        if self.discard_confirmed {
            self.documents.quit_approved.insert(self.documents.active_id);
        }
        if self.unsaved_prompt.is_some() {
            return;
        }
        let dirty = self.next_dirty_for_quit();
        let Some(id) = dirty else {
            for slot in self.documents.slots.iter_mut().filter_map(Option::as_mut) {
                slot.state.post_jobs.stop();
            }
            self.accept_quit();
            return;
        };
        if id != self.documents.active_id && self.post_jobs.busy() {
            *self.status = String::from("quit waits: finish or cancel the running post first");
            return;
        }
        if id != self.documents.active_id && !self.activate_document_inner(id, true) {
            self.cancel_document_quit();
            return;
        }
        self.unsaved_prompt = Some(CommandKind::Quit);
        *self.status = String::from("unsaved changes");
    }

    pub(crate) fn resume_document_quit(&mut self) {
        if self.documents.quitting && self.unsaved_prompt.is_none() && self.mode_prompt.is_none()
            && !self.post_jobs.busy() {
            self.request_quit_documents();
        }
    }

    pub(crate) fn approve_current_document_quit(&mut self) {
        self.documents.quitting = true;
        self.documents.quit_approved.insert(self.documents.active_id);
    }

    pub(crate) fn cancel_document_quit(&mut self) {
        self.documents.quitting = false;
        self.documents.quit_approved.clear();
    }

    fn close_active_document(&mut self) {
        if self.refuse_document_post() {
            return;
        }
        if self.document_work_busy() {
            *self.status = String::from("document close refused: finish or cancel the running work first");
            return;
        }
        if self.documents.count() == 1 {
            let mut documents = std::mem::take(&mut self.documents);
            let fresh = self.fresh_state();
            let mut outgoing = std::mem::replace(self, fresh);
            self.swap_application(&mut outgoing);
            self.doc_version = outgoing.doc_version.saturating_add(1);
            let id = documents.allocate_id();
            documents.slots.clear();
            documents.active = 0;
            documents.active_id = id;
            documents.quitting = false;
            documents.quit_approved.clear();
            self.documents = documents;
            outgoing.ai_chat.shutdown();
            self.home_page = Some(self.doc_version);
            *self.status = String::from("closed document");
            drop(outgoing);
            camcraft_app::world::forget_closed_document();
            return;
        }
        let mut documents = std::mem::take(&mut self.documents);
        documents.ensure_slots();
        let old_index = documents.active;
        let target = (old_index + 1 < documents.slots.len())
            .then_some(old_index + 1)
            .or_else(|| old_index.checked_sub(1))
            .filter(|target| documents.slots[*target].is_some());
        let Some(target) = target else {
            self.documents = documents;
            *self.status = String::from("document close refused: no next document is open");
            return;
        };
        let Some(incoming) = documents.slots[target].take() else {
            self.documents = documents;
            *self.status = String::from("document close refused: the next document disappeared");
            return;
        };
        let mut outgoing = std::mem::replace(self, *incoming.state);
        self.swap_application(&mut outgoing);
        self.clear_switch_ephemera();
        outgoing.ai_chat.shutdown();
        documents.slots.remove(old_index);
        let target = target.saturating_sub(usize::from(target > old_index));
        documents.active = target;
        documents.active_id = incoming.id;
        self.documents = documents;
        self.home_page = None;
        *self.status = String::from("closed document");
        drop(outgoing);
        camcraft_app::world::forget_closed_document();
    }

    fn next_dirty_for_quit(&self) -> Option<DocumentId> {
        let approved = &self.documents.quit_approved;
        if self.history.is_dirty() && !approved.contains(&self.documents.active_id) {
            return Some(self.documents.active_id);
        }
        self.documents.slots.iter().filter_map(Option::as_ref).find_map(|slot| {
            (slot.state.history.is_dirty() && !approved.contains(&slot.id)).then_some(slot.id)
        })
    }
}
