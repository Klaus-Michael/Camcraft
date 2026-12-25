//! Stable document identities and slot types for the move-only shell.
//! Provenance: CamCraft's own IDs and slots; no third-party implementation.

use std::collections::HashSet;
use std::path::PathBuf;

use super::super::State;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocumentId(u64);

impl DocumentId {
    #[must_use]
    pub const fn from_value(value: u64) -> Self {
        Self(value)
    }

    pub(super) const fn new(value: u64) -> Self {
        Self::from_value(value)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSummary {
    pub id: DocumentId,
    pub name: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub read_only: bool,
    pub active: bool,
}

pub(super) struct DocumentSlot {
    pub(super) id: DocumentId,
    pub(super) state: Box<State>,
}

pub struct Documents {
    pub(super) slots: Vec<Option<DocumentSlot>>,
    pub(super) active: usize,
    pub(super) active_id: DocumentId,
    pub(super) next_id: u64,
    /// How many documents were put in a tab that was open already.
    pub(super) installs: u64,
    pub(super) quitting: bool,
    pub(super) quit_approved: HashSet<DocumentId>,
}

impl Default for Documents {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            active: 0,
            active_id: DocumentId::new(1),
            next_id: 2,
            installs: 0,
            quitting: false,
            quit_approved: HashSet::new(),
        }
    }
}

impl Documents {
    pub(super) fn ensure_slots(&mut self) {
        if self.slots.is_empty() {
            self.slots.push(None);
            self.active = 0;
        }
    }

    pub(super) fn allocate_id(&mut self) -> DocumentId {
        let id = DocumentId::new(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub(super) fn count(&self) -> usize {
        self.slots.len().max(1)
    }
}
