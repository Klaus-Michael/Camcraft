//! Work-offset command dispatch and post-warning status formatting on `State` (#6132).
//!
//! Provenance: extracted from `state.rs` to keep it at or below its baseline line count.

use camcraft_app::commands::SetSetupWorkOffset;

use super::{ErrorScope, State};

impl State {
    pub(super) fn set_setup_work_offset(&mut self, setup: &str, slot: Option<usize>) {
        match SetSetupWorkOffset::new(&self.world, setup, slot) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                let word = camcraft_app::setup::wcs_name(&self.world, Some(setup));
                *self.status = format!("{setup} WCS posts as {word}");
            }
            Err(err) => {
                self.refuse(ErrorScope::Setup, format!("work offset not changed: {err}"));
            }
        }
    }

    pub(super) fn set_document_work_offset(&mut self, slot: Option<usize>) {
        match SetSetupWorkOffset::for_context(&self.world, None, slot) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                let word = camcraft_app::setup::wcs_name(&self.world, None);
                *self.status = format!("WCS posts as {word}");
            }
            Err(err) => {
                self.refuse(ErrorScope::Setup, format!("work offset not changed: {err}"));
            }
        }
    }

    /// Append deduplicated non-blocking post warnings to `self.status` (#6132).
    pub(crate) fn append_post_warnings<'a>(&mut self, warnings: impl IntoIterator<Item = &'a str>) {
        let mut unique: Vec<&'a str> = Vec::new();
        for w in warnings {
            if !unique.contains(&w) {
                unique.push(w);
            }
        }
        if !unique.is_empty() {
            self.warn_post(&unique.join("; "));
        }
    }
}
