//! The drive chains of a selection in world 3D, for the kinds that ride
//! picked edges where they stand. Split out of `selection.rs` (#6509
//! review, the 400-line law).
//!
//! Provenance: our own design notes (M5.1 J, #6509); no vendor material
//! consulted.

use flecs_ecs::prelude::Entity;

use super::*;

/// The drive chains, in WORLD 3D (M5.1 J): the same entity/name/
/// hash-id resolution [`super::selection_geometry_impl`]'s walk does, read
/// through the transform instead of projected to XY - for the
/// drive-curve kinds the chain is the path where it STANDS, and a
/// shadow of a space curve is not the curve. A closed chain and an
/// open run are both welcome: the ball rides the points either way,
/// and the kernel's winding law reads the rest. Face and Patch picks
/// are refused by name - these kinds ask for curves, not boundaries.
/// Resolution errors quote the same labels the 2D walk quotes, so a
/// re-pick instruction reads identically in both.
pub(in crate::operation) fn drive_chains(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    kind: &str,
    close_rings: bool,
) -> Result<Vec<Vec<Point3>>, GenError> {
    let mut out: Vec<Vec<Point3>> = Vec::new();
    // One name lookup per body, not per pick (#7693): every pick of one
    // body names that same body, and a name lookup walks every named
    // entity. The label comes from the entity this loop resolved.
    let mut resolved: HashMap<&str, Option<Entity>> = HashMap::new();
    for g in items {
        let entity = *resolved
            .entry(g.entity.as_str())
            .or_insert_with(|| model::find_by_name(world, &g.entity));
        let Some(entity) = entity else {
            return Err(GenError::Invalid(format!(
                "the selection names '{}', which is gone",
                g.entity
            )));
        };
        let Some(features) = model::features_of(world, &entity) else {
            return Err(GenError::Invalid(format!(
                "'{}' has no geometry to select from",
                g.entity
            )));
        };
        let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
        let label = crate::pick::geo_label_on(world, &entity, g);
        match g.feature {
            FeatureSel::Chain(cid) => {
                let Some(c) = crate::pick::resolve_chain_of(world, &entity, &features, cid) else {
                    return Err(GenError::Invalid(format!(
                        "{label} is no longer in the model: re-pick it"
                    )));
                };
                let mut pts: Vec<Point3> = feature::chain_points(&features, &c)
                    .iter()
                    .map(|p| transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot))
                    .collect();
                // #6509: `chain_points` drops a closed chain's closing
                // vertex; a reader that tells a loop from a run by its
                // ends gets the closing point back.
                if close_rings
                    && c.closed
                    && pts.len() >= 3
                    && let Some(&first) = pts.first()
                {
                    pts.push(first);
                }
                if pts.len() < 2 {
                    // A one-point chain cannot carry a pass: the
                    // kernel's refusal would speak of drive curves
                    // while the pick is the one to blame - name it here.
                    return Err(GenError::Invalid(format!(
                        "{label} holds a single point - re-pick a real edge"
                    )));
                }
                out.push(pts);
            }
            FeatureSel::Face(_) | FeatureSel::Patch(_) => {
                return Err(GenError::Invalid(format!(
                    "{label} is a face - {kind} machines the picked EDGE CHAINS where they stand; machine this face's boundary as a chain, or use 5-Axis Contour for the model's own pattern"
                )));
            }
            FeatureSel::Vertex(_) => {
                return Err(GenError::Invalid(format!(
                    "{label} is a point - {kind} machines picked EDGE CHAINS; pick the edges through it"
                )));
            }
            FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
                return Err(GenError::Invalid(format!(
                    "{label} is a DXF sketch feature, not a 3D model edge chain"
                )));
            }
        }
    }
    if out.is_empty() {
        return Err(GenError::Empty(format!(
            "{kind} machines picked edge chains - pick edges in the Geometry section"
        )));
    }
    Ok(out)
}
