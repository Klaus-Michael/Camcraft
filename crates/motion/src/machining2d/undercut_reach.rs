//! The reach law of the Slot Undercut's passes (#8135): the widest
//! stepover that leaves no strip of the slot standing between two passes.
//!
//! Derivation. A pass cuts, at height `s` above the tip, the width
//! `2 rho(s)` of the cutter's own profile. Two passes `d` apart meet at
//! that height where `d <= 2 rho(s)`. The heights that count are those of
//! the material, `0..=min(head, depth)`. So the limit is:
//! - T-slot and keyseat: a disc cuts its diameter at each height, but a
//!   corner radius rounds the rim at the tip: the flat bottom face cuts
//!   only `r - corner_r` to each side at the floor, and a strip stands
//!   there between passes wider than that flat. The limit is the flat,
//!   the diameter less two corner radii (#8135 rework).
//! - Dovetail: the narrowest width of the head within the material - the
//!   top of the flank, or the flat inside a corner radius at the tip. A
//!   wider step leaves a wedge under the roof or a ridge on the floor.
//! - Lollipop: a ball has no flat, so each step leaves ridges and no step
//!   clears the floor whole. Its limit is the widest width within the
//!   material: past it a strip stands from the floor to the roof (or to
//!   the top of the material). Under it, ridges over a tenth of the ball radius are
//!   named in a note.
//!
//! The passes stand at `0, step, 2 step .. h` to each side, so the widest
//! gap is `min(step, h)`: a slot so narrow that `h` is within the limit
//! has no strip at any stepover, and is not refused.
//!
//! Provenance: our own; plain geometry of the cutter profile
//! (`camcraft_tools::undercut`). No vendor material consulted.

use camcraft_tools::undercut::{Head, Undercut};

use super::face::GenError;

/// The widest distance between two passes that `cutter` clears in material
/// `depth` mm deep over the undercut's floor. `None` reads the whole head.
#[must_use]
pub fn undercut_step_limit(cutter: &Undercut, depth: Option<f64>) -> f64 {
    let depth = depth.filter(|d| *d > 0.0).unwrap_or(f64::INFINITY);
    2.0 * match cutter.head {
        // The flat at the floor: the diameter less two corner radii.
        // `max`/`min` keep a garbage corner radius at the old reading.
        Head::Disc { corner_r } => cutter.r - corner_r.max(0.0).min(cutter.r),
        // The profile widens up to its corner's equator and narrows from
        // there, so its narrowest point is at one end of the material.
        Head::Dove { .. } => cutter.rho(0.0).min(cutter.rho(cutter.head_top().min(depth))),
        Head::Ball => cutter.rho(cutter.r.min(depth)),
    }
}

/// Refuses by name a `stepover` whose passes, out to `h` on each side of
/// the centreline, leave a strip standing in material `depth` mm deep.
pub(super) fn clears(cutter: &Undercut, stepover: f64, h: f64, depth: Option<f64>) -> Result<(), GenError> {
    let limit = undercut_step_limit(cutter, depth);
    if stepover.min(h) <= limit + 1e-9 {
        return Ok(());
    }
    // Rounded down, so the value in the text is always accepted.
    let most = (limit * 1e3 + 1e-6).floor() * 1e-3;
    if most <= 0.0 {
        return Err(GenError::Invalid(format!(
            "stepover {stepover:.3} mm leaves ridges on the slot floor: the corner radius leaves the {} mm head no flat - use a cutter with a smaller corner radius",
            2.0 * cutter.r
        )));
    }
    let whose = match cutter.head {
        Head::Disc { corner_r } => {
            if corner_r > 0.0 { "the width of its flat at the floor" } else { "the width of its head" }
        }
        Head::Dove { .. } => "the narrow end of its head",
        Head::Ball => "the width of its ball in the material",
    };
    Err(GenError::Invalid(format!(
        "stepover {stepover:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for this tool, {whose})"
    )))
}

/// The note of a ball's ridges between passes `stepover` apart, out to `h`
/// on each side: `None` for a head with a flat, for a single pass and for
/// ridges under a tenth of the ball radius.
pub(super) fn ridge_note(cutter: &Undercut, stepover: f64, h: f64) -> Option<String> {
    let gap = stepover.min(h);
    if cutter.head != Head::Ball || gap <= 1e-9 {
        return None;
    }
    let half = (gap * 0.5).min(cutter.r);
    let ridge = cutter.r - (cutter.r * cutter.r - half * half).max(0.0).sqrt();
    (ridge > 0.1 * cutter.r).then(|| format!(
        "a ball has no flat: its passes {gap:.3} mm apart leave ridges up to {ridge:.3} mm high on the slot floor - lower the stepover for lower ridges"
    ))
}

#[cfg(test)]
#[path = "undercut_reach_tests.rs"]
mod tests;
