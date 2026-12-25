//! 2D Offset on the path kernel (#4884): the area cleared by offset rings,
//! which are the rings of the V2 2D Pocket (`pocket_v2`, Waterline). The
//! accepted design gives both kinds the one base strategy "offset rings"
//! (`docs/design/path-kernel-k0-rev3.md` 1.2), as the old planner does. This
//! module has no geometry of its own: it names 2D Offset in each refusal.
//! Provenance: our own design record `docs/decisions/4884-v2-offset.md`.

use super::corner_relief::CornerRelief;
use super::face::GenError;
use super::pocket::PocketParams;
use super::pocket_strategy::PocketStrategy;
use super::pocket_v2::{V2_POCKET, pocket_v2, pocket_v2_settings};
use crate::cl::Toolpath;
use crate::geo2d::Region;

/// The text that leads each refusal that names a feature.
pub const V2_OFFSET: &str = "V2 2D Offset";

/// `p` on the rings: 2D Offset has no strategy of its own to choose.
fn on_rings(p: &PocketParams) -> PocketParams {
    PocketParams { strategy: PocketStrategy::Waterline, ..*p }
}

/// A refusal of the shared ring planner, with the name of this kind.
fn renamed(e: GenError) -> GenError {
    match e {
        GenError::Invalid(text) => GenError::Invalid(match text.strip_prefix(V2_POCKET) {
            Some(rest) => format!("{V2_OFFSET}{rest}"),
            None => text,
        }),
        other => other,
    }
}

/// True when no setting of `p` alone is refused ([`pocket_v2_settings`]).
#[must_use]
pub fn offset_v2_settings(p: &PocketParams, corner_relief: &CornerRelief) -> bool {
    pocket_v2_settings(&on_rings(p), corner_relief)
}

/// The V2 path of a 2D Offset of `walls` (each outline with the
/// islands inside it, as `pocket_v2`), or
/// the refusal by name. The caller checks the stock above Top of Part.
pub fn offset_v2(p: &PocketParams, walls: &Region, corner_relief: &CornerRelief) -> Result<Toolpath, GenError> {
    pocket_v2(&on_rings(p), walls, corner_relief).map_err(renamed)
}

#[cfg(test)]
#[path = "offset_v2_tests.rs"]
mod tests;
