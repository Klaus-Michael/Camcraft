//! The finish of the Rotary Flow emitter: the program handed back with
//! the kernel's notes, refused when no move survived or a move left the
//! finite horizon.
//!
//! Provenance: moved without a change of behaviour from
//! `rotary_flow_emit.rs` (#6461), to keep that file under 400 lines
//! once #6356 merged; our own code.

use crate::cl::Toolpath;
use crate::machining2d::GenError;

use super::Emitter;

impl Emitter<'_> {
    /// The moves written so far (#7574: the ladder's trace reads which
    /// moves a pass wrote).
    pub(in crate::multiaxis) fn count(&self) -> usize {
        self.builder.as_ref().map_or(0, |b| b.moves_len())
    }

    /// The finished program; `notes` ride the path to the status
    /// line, the kernel's own statements of what it did.
    pub(in crate::multiaxis) fn finish(mut self, notes: Vec<String>) -> Result<Toolpath, GenError> {
        let kind = self.kind;
        let none = || {
            GenError::Empty(format!(
                "{kind} planned no moves - no band survived the picks"
            ))
        };
        let b = self.builder.take().ok_or_else(none)?;
        let mut out = b.finish();
        if out.moves.is_empty() {
            return Err(none());
        }
        if !out.all_finite() {
            return Err(GenError::Invalid(format!(
                "a {kind} path left the finite horizon"
            )));
        }
        out.notes = notes;
        Ok(out)
    }
}
