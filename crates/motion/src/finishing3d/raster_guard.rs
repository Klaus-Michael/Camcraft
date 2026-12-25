//! The raster family's shared refusal and note: the placement cap of a line family, and the waterlines-off note.
//! Moved from `raster.rs` (#7666, structure only: the 400-line rule).
//!
//! Provenance: our own design notes. No vendor material consulted.

use crate::cl::PathBuilder;
use crate::geometry::Triangle;
use crate::machining2d::GenError;

use super::params::{Finish3DParams, SPLIT_MZ, WATERLINES_OFF_NOTE};

/// Steep facets (`|m_z| < SPLIT_MZ`, >45 deg off horizontal) whose Z range
/// enters `[bottom_z, top_z + 2r]`, left uncut when `waterlines` is off.
pub(super) fn count_steep_flanks(facets: &[Triangle], bottom_z: f64, top_z: f64, r: f64) -> usize {
    facets
        .iter()
        .filter(|f| {
            let m = f.normal();
            if !m.is_finite() {
                return false;
            }
            let len2 = m.x * m.x + m.y * m.y + m.z * m.z;
            if len2 <= 0.5 || m.z.abs() >= SPLIT_MZ {
                return false;
            }
            let zmin = f.a.z.min(f.b.z).min(f.c.z);
            let zmax = f.a.z.max(f.b.z).max(f.c.z);
            zmax > bottom_z + 1e-6 && zmin <= top_z + 2.0 * r + 1e-6
        })
        .count()
}

/// Emit a visible path note when `waterlines` is off and steep flanks stand
/// uncut inside the requested depth window (#2811).
pub(super) fn note_waterlines_off(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    facets: &[Triangle],
) {
    let steep = count_steep_flanks(facets, p.bottom_z, p.top_z, r);
    if steep > 0 {
        b.note_lost(format!(
            "{WATERLINES_OFF_NOTE} {steep} steep flank facet(s) (>45 deg) left uncut - raster passes only, leaving steep material or large scallops for downstream rest or a waterline pass"
        ));
    }
}

/// The placement refusals, shared: a spacing without a number is
/// refusal, never a silent skip (the `step_positive` law of the
/// raster, spoken in polar words); and a family needing more
/// ground lines than the cap is the user's stepover asking for
/// hours of path - widen it, or the tolerance, and try again.
pub(super) fn placement_guard(step: f64, lines: f64, family: &str, cap: f64) -> Result<(), GenError> {
    let step_positive = step > 0.0;
    if !step_positive || lines > cap {
        return Err(GenError::Invalid(format!(
            "{family} needs {} ground lines at stepover {:.4} (cap {cap}): widen the stepover or the tolerance",
            lines.max(0.0) as i64,
            step,
        )));
    }
    Ok(())
}
