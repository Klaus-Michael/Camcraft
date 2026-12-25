//! The Rotary Flow operation's refusal of a tangential lead together with
//! a stepdown or a stock to leave (#6762 part 1b, until #7839).
//!
//! Provenance: our own composition; no vendor material consulted.

use crate::machining2d::GenError;
use crate::multiaxis::RotaryLead;

/// Refuses, by name, a tangential `lead` on a stepdown level (`stepped`)
/// or with a stock to leave `s` above 0. The lead's tool column reads
/// the whole tool along it, grown by the leave (#8018), but neither
/// combination is proved end to end through this operation: a level's
/// lead is not read against the stock the level above left or the
/// level's own floor, and a lead whose pose turns can bring the posted
/// tool nearer than the grown column holds. Off, or neither set, passes.
pub(super) fn refuse(lead: RotaryLead, s: f64, stepped: bool) -> Result<(), GenError> {
    if lead.radius().is_none() {
        return Ok(());
    }
    if stepped {
        return Err(GenError::Invalid(
            "Rotary Flow: the tangential lead is not proved on a stepdown level - a level's lead \
             is read against the part, not the stock the level above left or the level's own \
             floor; turn the lead off, or clear the stepdown"
                .into(),
        ));
    }
    if s > 0.0 {
        return Err(GenError::Invalid(format!(
            "Rotary Flow: the tangential lead is not proved with a stock to leave - the lead's \
             tool column reads the tool grown by the {s:.3} mm allowance, but a lead with an \
             allowance is not yet proved end to end through this operation; turn the lead off, \
             or set the stock to leave to 0"
        )));
    }
    Ok(())
}
