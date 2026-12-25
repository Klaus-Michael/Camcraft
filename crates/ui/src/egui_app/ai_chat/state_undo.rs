//! Undo ownership for a completed AI turn.
//! Provenance: CamCraft's own History and AI turn ownership; no third-party implementation.

use camcraft_app::commands::History;

use crate::state::World;
use super::state::AiChatState;

impl AiChatState {
    /// Revert all contiguous commands executed during `turn_id` when no
    /// later edits exist.
    pub(crate) fn undo_turn(
        &mut self,
        turn_id: u64,
        world: &World,
        history: &mut History,
        doc_version: &mut u64,
        status: &mut String,
    ) {
        let Some(turn) = self.turns.iter_mut().find(|turn| turn.id == turn_id) else {
            let message = format!("AI turn {turn_id} belongs to a different document");
            self.last_error = Some(message.clone());
            *status = message;
            return;
        };
        match turn.undo(world, history, doc_version) {
            Ok(message) => {
                self.last_error = None;
                *status = message;
            }
            Err(message) => {
                self.last_error = Some(message.clone());
                *status = message;
            }
        }
    }
}
