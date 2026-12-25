//! The reach law of the V-carve's flat clearing (#8134): the widest floor
//! stepover that leaves no rib of the full depth on the floor.
//!
//! Derivation. With the tip `d` under the top plane the cone cuts, in that
//! plane, a circle of radius `R = d tan(angle / 2)`. A rib keeps its full
//! height where the top plane is farther than `R` from each pass. The
//! rings stand at even insets, `step` apart. The nearest pass to a point of
//! the floor is no farther than the point's inset past the last ring
//! outside it (the way to its nearest wall crosses that ring), so no
//! farther than `step`: that bound is met in the middle of the floor,
//! where the next ring vanishes, and it is why half the cone's width, and
//! not all of it, is the limit. Two parallel rings alone would hold to
//! `2 R`; a square corner to `R (1 + sin 45)`, about `1.7 R`. The first
//! ring stands a margin farther in than one step, so the limit is `R` less
//! that margin.
//!
//! A sharp tip leaves a ridge at each stepover: `step / tan(angle / 2)` at
//! the highest, in the middle. That is normal for the tool; a ridge that
//! is a large share of the depth is named in a note.
//!
//! `R` is read at the final depth: a rib that an earlier level leaves is
//! cut by the level under it.
//!
//! Provenance: our own; the cone law of `vcarve` and plain offset
//! geometry. No vendor material consulted.

use crate::geo2d::Region;

use super::face::GenError;
use super::vcarve::{FLOOR_MARGIN, MIN_STEPOVER, VCarveParams};
use super::vcarve_walk::ALLOW;

/// The share of the carving depth past which a ridge is named.
const NOTED_SHARE: f64 = 0.25;

/// The radius the cone cuts in the top plane at the final `depth`.
fn reach(p: &VCarveParams, depth: f64) -> f64 {
    depth * p.tan_half()
}

/// Refuses by name a floor stepover whose rings can leave a rib of the
/// full `depth`. A carving without flat clearing reads no floor stepover,
/// and a floor no wider than the cone reaches from its walls has no place
/// for a rib: both pass at each value.
pub(super) fn clears(region: &Region, p: &VCarveParams, depth: f64) -> Result<(), GenError> {
    let r = reach(p, depth);
    let limit = r - FLOOR_MARGIN;
    if !p.flat_clear || p.flat_stepover <= limit + 1e-9 || region.offset(-(2.0 * r + ALLOW))?.is_empty() {
        return Ok(());
    }
    // Rounded down, so the value in the text is always accepted.
    let most = (limit * 1e3 + 1e-6).floor() * 1e-3;
    if most < MIN_STEPOVER {
        return Err(GenError::Invalid(format!(
            "floor stepover {:.3} mm leaves bands the tool cannot reach: at {depth:.3} mm deep the cone is only {:.3} mm wide - carve deeper, use a wider V-bit angle, or clear the floor with an end mill",
            p.flat_stepover,
            2.0 * r
        )));
    }
    Err(GenError::Invalid(format!(
        "floor stepover {:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for this carving: half the width of the cone at {depth:.3} mm deep)",
        p.flat_stepover
    )))
}

/// The note of the ridges on the floor of the final level, which laid
/// `rings` rings: `None` without a floor, and for low ridges.
pub(super) fn ridge_note(region: &Region, p: &VCarveParams, depth: f64, rings: usize) -> Result<Option<String>, GenError> {
    if !p.flat_clear {
        return Ok(None);
    }
    let r = reach(p, depth);
    let named = NOTED_SHARE * r;
    let gap = p.flat_stepover + FLOOR_MARGIN;
    // A floor is what stands past the wall pass; a ridge as high as the
    // share needs a floor that wide on each side of its middle.
    if rings == 0 && !region.offset(-(r + ALLOW + FLOOR_MARGIN))?.is_empty() {
        return Ok(Some(format!(
            "V-carve: flat clearing laid no ring - the floor is narrower than the {:.3} mm floor stepover, and a ridge up to {:.3} mm high stays in its middle",
            p.flat_stepover,
            gap.min(r) / p.tan_half()
        )));
    }
    if gap <= named || region.offset(-(r + ALLOW + named))?.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "V-carve: floor rings {:.3} mm apart leave ridges up to {:.3} mm high on the floor - lower the floor stepover for lower ridges",
        p.flat_stepover,
        gap.min(r) / p.tan_half()
    )))
}
