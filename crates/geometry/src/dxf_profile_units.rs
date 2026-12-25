//! The unit rule of the profile DXF import (#4711): a drawing that states no units is refused.
//! Provenance: our own refusal law over the Autodesk DXF HEADER $INSUNITS codes.

use crate::drawing::{Unit, Units};
use crate::dxf_profile::{
    ClosedProfile, HalfProfile, ProfileError, extruded_from_dxf_with_units,
    spun_from_dxf_with_units,
};

/// Millimetres for each drawing unit. The unit that the file states wins when the call gives none.
/// `stated` is the caller's unit for a file that states none. Without it
/// such a file is refused: a guess can make a fixture solid 25.4 times too
/// small, and a collision check then passes. A file unit that differs from
/// an explicit caller unit is refused by name with both units (#6559): the
/// fixture would be 1000 times too large, and a collision check would pass.
pub(crate) fn dxf_scale(units: Units, stated: Option<Unit>) -> Result<f64, ProfileError> {
    if let Some(conflict) = units.conflict_with(stated) {
        return Err(ProfileError(conflict));
    }
    match (units, stated) {
        (Units::Known(unit), _) | (Units::MissingOrUnitless, Some(unit)) => {
            Ok(unit.millimeters_per_unit())
        }
        (Units::MissingOrUnitless, None) => Err(ProfileError(
            "the DXF file states no units ($INSUNITS is absent or 0) - state the drawing units, \
             or set $INSUNITS in the drawing; a unit is never guessed"
                .into(),
        )),
        (Units::Unsupported(code), _) => Err(ProfileError(format!(
            "DXF declares unsupported $INSUNITS code {code}"
        ))),
    }
}

/// Extract a turning fixture spun half-profile from DXF bytes (`CENTRELINE` + half-profile).
/// A file that states no units is refused by name.
pub fn spun_from_dxf(bytes: &[u8]) -> Result<HalfProfile, ProfileError> {
    spun_from_dxf_with_units(bytes, None)
}

/// Extract a milling extruded closed profile + depth from DXF bytes.
/// A file that states no units is refused by name.
pub fn extruded_from_dxf(
    bytes: &[u8],
    depth_mm: Option<f64>,
) -> Result<(ClosedProfile, f64), ProfileError> {
    extruded_from_dxf_with_units(bytes, depth_mm, None)
}
