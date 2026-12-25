//! The feature-kind door (#7627): a picked feature that the operation's
//! kind cannot use is refused at the pick, by name, in the one check that
//! `SetOperationGeometry` runs for the viewport and for MCP alike. The
//! refusals that the generation walks would make later are said here,
//! before anything lands in the History; Generate stays the backstop.
//! One arm for each family of kinds (#7644): the type is refused here
//! when that kind's generator, or the older MCP door, already refuses it
//! by name. A kind whose generator still cuts the model and only notes
//! an unused pick keeps the pick.
//!
//! Provenance: our own rule over this crate's selection model (which
//! feature a kind reads); no vendor material.

use flecs_ecs::prelude::World;

use super::super::{FeatureSel, GeoSel, OpParams};

/// The refusal of the first pick in `items` that the kind of `params`
/// cannot use, or `None` when each pick is of a usable type.
#[must_use]
pub fn feature_kind_refusal(world: &World, params: &OpParams, items: &[GeoSel]) -> Option<String> {
    let bad = items.iter().find(|g| !type_ok(params, &g.feature, items))?;
    let name = crate::pick::geo_label(world, bad);
    Some(type_why(params, &name, &bad.feature))
}

/// Whether `feature` is a type this kind's generator reads.
fn type_ok(params: &OpParams, feature: &FeatureSel, items: &[GeoSel]) -> bool {
    match params {
        // Hole list: a round wall or a round edge. A flat face or a
        // point is not a hole. It is a height source when a height
        // reads From: Selection and the list already holds a hole
        // (#7650 audit 7848662004): clearance, retract, top and bottom
        // measure that face. A DXF sketch never feeds either use.
        OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. } => {
            matches!(feature, FeatureSel::Patch(_) | FeatureSel::Chain(_))
                || face_or_point_for_height(params, feature)
        }
        // The picks ARE the path (`drive_chains`). Deburr is not in
        // this arm: a face, patch or vertex names the model the ride
        // reads, and only `exclude_edges` must be a chain.
        OpParams::MultiAxisContour { .. }
        | OpParams::RotaryFlow { .. }
        | OpParams::RotaryGuided { .. }
        | OpParams::Trace { edge: Some(_), .. } => matches!(feature, FeatureSel::Chain(_)),
        // Two edges, one floor face, or a DXF slot outline (`slot_pick`,
        // `slot_sketch`).
        OpParams::Slot { .. } | OpParams::TrochoidalSlot { .. } => matches!(
            feature,
            FeatureSel::Face(_) | FeatureSel::Chain(_) | FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)
        ),
        // The cut keeps to picked faces (`rotary_picks`, `sinker_faces`).
        // A patch is the welded wall of those faces.
        OpParams::RotaryParallel { .. } | OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) => {
            matches!(feature, FeatureSel::Face(_) | FeatureSel::Patch(_))
        }
        // `finish_picks` keeps the faces and notes an edge or a point.
        // That note is a height source when a height reads From:
        // Selection. A 3D Pocket with no face is refused by name, so
        // the list must hold one. A chain that is not a height source
        // stays refused: it must not look like part of the cut.
        OpParams::Pocket3D { .. } | OpParams::Finish3D { .. } => {
            matches!(feature, FeatureSel::Face(_) | FeatureSel::Patch(_)) || height_edge_or_point(params, feature, items)
        }
        // `rotary_picks`: these two refuse every selection by name.
        OpParams::RotaryContour { .. } | OpParams::RotaryOffset { .. } => false,
        // `probe_seed` reads a face, an edge, a wall or a corner.
        OpParams::Probe { .. } => !matches!(feature, FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)),
        // A point bounds no region (the MCP door's older rule). A
        // mesh-driven kind that does not read the selection still stores
        // it; this door does not invent a refusal for that kind.
        _ => !super::super::selection_drives_region(params) || !matches!(feature, FeatureSel::Vertex(_)),
    }
}

/// A flat face or a point measures a From: Selection height. It does
/// not become a hole, so the list must already hold one.
fn face_or_point_for_height(params: &OpParams, feature: &FeatureSel) -> bool {
    if !matches!(feature, FeatureSel::Face(_) | FeatureSel::Vertex(_)) {
        return false;
    }
    let held = match params {
        OpParams::Drill { holes, cross, .. } => !holes.is_empty() || !cross.is_empty(),
        OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => !holes.is_empty(),
        _ => false,
    };
    if !held {
        return false;
    }
    let mut uses = false;
    params.for_each_height(|h| uses |= h.reference.is_selection());
    uses
}

/// An edge or a point measures a From: Selection height. It is not a
/// face of the cut. A 3D Pocket still needs a face in the same list:
/// without one the generator refuses the selection by name. A 3D
/// Finish notes the extra pick and still cuts.
fn height_edge_or_point(params: &OpParams, feature: &FeatureSel, items: &[GeoSel]) -> bool {
    if !matches!(feature, FeatureSel::Chain(_) | FeatureSel::Vertex(_)) {
        return false;
    }
    let mut uses = false;
    params.for_each_height(|h| uses |= h.reference.is_selection());
    if !uses {
        return false;
    }
    if matches!(params, OpParams::Pocket3D { .. }) {
        return items.iter().any(|g| matches!(g.feature, FeatureSel::Face(_) | FeatureSel::Patch(_)));
    }
    true
}

fn type_why(params: &OpParams, name: &str, feature: &FeatureSel) -> String {
    let label = params.kind().info().label;
    match params {
        OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. } => {
            let what = match params {
                OpParams::Thread { external: true, .. } => "bosses",
                _ => "holes",
            };
            let shape = match feature {
                FeatureSel::Vertex(_) => "a point",
                FeatureSel::Face(_) => "a flat face",
                _ => "not a round wall or a round edge",
            };
            format!(
                "{name} is {shape} - a {label} operation machines {what}: pick a round wall or a round edge, or use Detect holes"
            )
        }
        OpParams::MultiAxisContour { .. }
        | OpParams::RotaryFlow { .. }
        | OpParams::RotaryGuided { .. }
        | OpParams::Trace { edge: Some(_), .. } => {
            format!("{name} is not an edge chain - a {label} operation machines picked edge chains")
        }
        OpParams::Slot { .. } | OpParams::TrochoidalSlot { .. } => format!(
            "{name} is not an edge or a face - a {label} is picked by two opposite straight edges or one floor face"
        ),
        OpParams::Pocket3D { .. }
        | OpParams::Finish3D { .. }
        | OpParams::RotaryParallel { .. }
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_) => {
            format!("{name} is not a face - a {label} keeps to picked faces")
        }
        OpParams::RotaryContour { .. } | OpParams::RotaryOffset { .. } => format!(
            "{name} is not used - a {label} cannot yet keep to picked faces; set the geometry to the whole model, or finish the picked faces with Rotary Parallel"
        ),
        OpParams::Probe { .. } => format!("{name} is a DXF sketch pick, which carries no 3D surface to probe"),
        _ => format!("{name} is a point - a {label} operation's area needs faces or edge chains"),
    }
}

#[cfg(test)]
#[path = "kind_door_tests.rs"]
mod tests;
