//! #5860: the two GUI deletes (Delete Selected, delete by name). Each
//! builds its command through `DeleteEntity::unreferenced`, the check that
//! the MCP `delete_model` runs: a model that an operation or a from-model
//! stock still uses stays, and the status line names that user.
//! Provenance: our own code over our own command layer; no vendor material.

use camcraft_app::commands::DeleteEntity;
use camcraft_app::commands::delete_entity::user_of;

use crate::state::{ErrorScope, State};

#[cfg(test)]
#[path = "state_delete_tests.rs"]
mod tests;

impl State {
    /// Delete each selected entity, one undo step for each. A refused one
    /// stays: the status line names its user, and the reason with the way
    /// out is the "Delete" row of the Issues card.
    pub(crate) fn delete_selected_entities(&mut self) {
        let mut done = 0usize;
        let mut kept = None;
        for name in self.selected_names() {
            match DeleteEntity::unreferenced(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    done += 1;
                }
                Err(err) => {
                    let word = match user_of(&self.world, &name) {
                        Some(user) => format!("{name} is used by {user}: not deleted"),
                        None => "delete failed".to_owned(),
                    };
                    kept = Some((word, err.to_string()));
                }
            }
        }
        if done > 0 {
            self.doc_version += 1;
            self.drop_gone_picks();
            *self.status = format!("deleted {done} model(s)");
        }
        match kept {
            Some((word, reason)) => self.fail("Delete", &word, reason),
            None if done > 0 => self.clear_reason("Delete"),
            None => {}
        }
    }

    /// Delete the entity named `name` (a Browser or page action), or refuse
    /// with the command's own words on the status line.
    pub(crate) fn delete_by_name(&mut self, name: &str) {
        match DeleteEntity::unreferenced(&self.world, name) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("deleted {name}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("delete failed: {err}")),
        }
    }
}
