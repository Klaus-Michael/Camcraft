//! Entry helpers for area-controls context resolution (split from `operation/boundary_ctx.rs`).

use super::*;

/// Whether `material` is a finished PART rather than the setup's stock -
/// the depth-aware verify's own test, shared with the job collector.
pub(in crate::operation) fn part_solid_of(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    material: &Material,
) -> bool {
    let stock_name = crate::setup::stock_entity_name(world, setup);
    !material.facets.is_empty()
        && match src {
            SrcRef::Stock => false,
            SrcRef::Entity(n) => *n != stock_name,
            SrcRef::Selection(items) => !items.is_empty() && items.iter().all(|g| g.entity != stock_name),
        }
}

/// [`area_ctx`] for a caller holding only the operation (the preview):
/// tool and material read here, the same reads generation makes.
pub(in crate::operation) fn area_ctx_of(world: &World, op: &Operation) -> Option<Result<AreaCtx, GenError>> {
    if !op.area.has_boundary_edits() {
        return None;
    }
    let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e));
    let Some(tool) = tool else {
        return Some(Err(GenError::Invalid(format!("no tool named '{}'", op.tool))));
    };
    let setup = op.setup.as_deref();
    let material = match material_of(world, setup, &op.src) {
        Ok(m) => m,
        Err(e) => return Some(Err(e)),
    };
    let part_solid = part_solid_of(world, setup, &op.src, &material);
    area_ctx(world, op, tool.diameter * 0.5, &material, part_solid)
}

// #5998: the salt in `op_stamp_salted` of the parent `boundary_ctx`.
#[cfg(test)]
#[path = "stamp_5998_tests.rs"]
mod picked_shrink_5998_tests;

// #8063: the salt of a 3D Finish with an include boundary.
#[cfg(test)]
#[path = "stamp_8063_tests.rs"]
mod finish_include_8063_tests;
