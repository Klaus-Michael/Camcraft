//! #7134: the region of a V-Carve on a whole placed DXF or outline-text profile.
//!
//! Provenance: original glue over this repo's `area_sketch` chain nesting and the stock
//! placement of `sketch`; the carve itself is the existing V-Carve kernel.

use flecs_ecs::prelude::World;

use crate::geo2d::Region;
use crate::geometry::sketch_chains::ChainError;
use crate::geometry::{Point3, quat_rotate_point};
use crate::machining2d::GenError;

use crate::operation::{OpParams, SrcRef, resolve_height};

/// The refusal when the profile has no closed chain at all.
const NO_CHAIN: &str = "a V-Carve needs a DXF profile with closed chains to carve";
/// Slack between a typed height and the profile or stock plane, in mm.
const Z_TOL: f64 = 1e-4;

/// True for a V-Carve whose source is one whole DXF profile. Picked chains of a profile
/// stay refused by `sketch_model::source_problem`.
#[must_use]
pub(crate) fn applies(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::VCarve { .. })
        && matches!(src, SrcRef::Entity(_))
        && !crate::sketch_model::source_profiles(world, src).is_empty()
}

/// The region that the closed chains of the whole profile bound: outlines are material
/// to carve, the chains nested in them (the counter of an "O") are islands.
pub(crate) fn resolve_region(world: &World, src: &SrcRef, params: &OpParams) -> Result<Region, GenError> {
    let OpParams::VCarve { tilt, .. } = params else {
        return Err(GenError::Invalid("not a V-Carve operation".into()));
    };
    if tilt.is_some() {
        return Err(GenError::Invalid("a V-Carve on a DXF profile takes no tilt. Clear the tilt.".into()));
    }
    let SrcRef::Entity(name) = src else {
        return Err(GenError::Invalid(NO_CHAIN.into()));
    };
    let Some((entity, sketch)) = crate::sketch::find(world, name) else {
        return Err(GenError::Invalid(format!("no DXF profile named '{name}'")));
    };
    // A whole drawing never loses a loop without a word: a carve on the chains that
    // are left would miss a shape that the drawing has.
    let lost = sketch.data.chains().rejected.iter().find(|r| {
        !matches!(r.error, ChainError::DuplicatePrimitive { .. } | ChainError::DuplicateChain { .. })
    });
    if let Some(r) = lost {
        return Err(GenError::Invalid(format!(
            "DXF profile '{name}' has unusable geometry on layer '{}': {}. Fix the drawing before it is carved.",
            r.layer, r.error
        )));
    }
    // The carve is laid out in XY from the top of the profile: a profile on a side or a
    // tilted face would be carved as its shadow, not where it lies.
    let Some(pose) = crate::sketch::world_pose(world, &entity) else {
        return Err(GenError::Invalid(format!("DXF profile '{name}' has no stock to lie on - set up stock first")));
    };
    let up = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
    if !up.is_finite() || up.x.hypot(up.y) > 1e-9 || up.z <= 0.0 {
        return Err(GenError::Invalid(format!("DXF profile '{name}' must lie on a horizontal stock face to be V-carved")));
    }
    refuse_heights(world, sketch.setup.as_deref(), src, params, name, pose.pos.z)?;
    super::closed_region(world, src, true, "V-Carve", NO_CHAIN).map(|r| r.region)
}

/// There is no solid to judge a carve on a profile against: the outlines lie on the stock top,
/// and the stock is the part. A Top under the outlines widens every letter past its outline,
/// and a Bottom under the stock cuts through it. Both are refused by name, before a path.
fn refuse_heights(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    name: &str,
    profile_z: f64,
) -> Result<(), GenError> {
    let OpParams::VCarve { top_z, bottom_z, .. } = params else {
        return Ok(());
    };
    let resolve = |h| resolve_height(world, setup, Some(src), h);
    let (Some(top), Some(bottom)) = (resolve(*top_z), resolve(*bottom_z)) else {
        return Err(GenError::Invalid("the V-Carve's Top or Bottom does not resolve".into()));
    };
    if top < profile_z - Z_TOL {
        return Err(GenError::Invalid(format!(
            "the V-Carve's Top Z{top:.3} is under DXF profile '{name}' at Z{profile_z:.3}: the cone would cut past the outlines. Set Top to the profile."
        )));
    }
    match crate::stock_corner::read(world, setup) {
        crate::stock_corner::Read::Unknown(why) => return Err(GenError::Invalid(why)),
        crate::stock_corner::Read::Box(stock) if bottom < stock.min.z - Z_TOL => {
            return Err(GenError::Invalid(format!(
                "the V-Carve's Bottom Z{bottom:.3} is under the stock bottom Z{:.3}: the carve could cut through the stock",
                stock.min.z
            )));
        }
        // No stock: nothing to judge the bottom against, as before.
        _ => {}
    }
    Ok(())
}
