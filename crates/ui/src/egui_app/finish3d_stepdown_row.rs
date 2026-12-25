//! The 3D Finish Waterline's "Stepdown" row (#1531): a ball spaces its
//! levels by the scallop law (Auto); a flat end mill or bull-nose cuts at
//! the stepdown stated here. It edits the page draft; Apply sends the
//! undoable `EditOperationParams`. Provenance: our own page code; no
//! vendor material consulted.

use super::fields::*;

/// What the row does: its hover text.
const STEPDOWN_HINT: &str = "Auto: a ball-nose spaces its levels by the scallop law from the cusp height. A flat end mill or bull-nose needs a stated stepdown: every level from Top to Bottom is cut as whole loops around the part, so shallow ground between levels keeps step marks. Stated with a ball-nose, the operation is refused";

/// Shown for the Waterline pattern only: the only one that reads it.
pub(super) fn stepdown_row(
    ui: &mut Ui,
    u: Unit,
    kind: OpType,
    pattern: camcraft_app::finishing3d::FinishPattern,
    stepdown: &mut Option<f64>,
) {
    if pattern != camcraft_app::finishing3d::FinishPattern::Waterline {
        return;
    }
    // #6888: the app's own seed, not a page constant.
    auto_opt(ui, "Stepdown", "Auto", stepdown, "scallop law (ball-nose)", auto_seed(kind, AutoField::Stepdown, SeedInputs::new()), |ui, s| num(ui, u, s));
    hint(ui, STEPDOWN_HINT);
}
