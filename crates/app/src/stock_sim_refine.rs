//! When the program gate judges the wall cells again on a finer lattice
//! (#2846, `camcraft_sim::stock_sim::refine_walls`).
//!
//! Provenance: our own design (docs/decisions/2846-sim-wall-overcut.md),
//! from the chord sagitta `r * (1 - cos(theta / 2))` of elementary
//! geometry. Nothing from vendor binaries or output.
//!
//! The sub-lattice is finer than the verdict tolerance, so it reads each
//! band a mesh leaves beside a wall:
//!
//! - **Only where the facets are the surface.** A model imported from a
//!   B-rep at full fidelity (a face table, no reduced-fidelity record)
//!   stands within the importer's chord cap, half the verdict tolerance,
//!   of its designed surface; the #299 slack absolves that band. A plain
//!   mesh (STL, OBJ) has no designed surface to measure its chords
//!   against: a finish pass on the circle a hole was fitted to stands
//!   past its chords by their sagitta, and a sub-cell verdict cannot tell
//!   that from an overcut (#689). Such a program keeps the column verdict.
//! - **Only without declared credits.** A chamfer's break, an engraving's
//!   mark and a corner relief are credited on the coarse columns after
//!   the verdict; a sub-cell conviction inside them is not one the credit
//!   reads. A program that declares one keeps the column verdict.
//! - **Only the one-frame grid.** The plain column grid holds the moves
//!   in their own frame; a carried body or a block left behind does not.

use super::{refine_walls, Deviation, Dexel, Planned, SimOp};
use crate::geometry::Triangle;
use crate::model;
use flecs_ecs::prelude::World;

/// Judge the wall cells of `dex` again when the law above allows it.
/// `planned` are the program's operations, all cut on `dex` in its own
/// frame. Returns the refinement's refusal by name, or `None` when it ran
/// or the law above did not ask for it.
///
/// A refusal (past the budget, most often) never drops the column
/// verdict: `dev` keeps each gouge it already held, and each column the
/// refinement convicted before it stopped. The caller says the refusal
/// beside that verdict (#7583 review).
pub(super) fn refine(
    world: &World,
    planned: &[Planned],
    dev: &mut Deviation,
    dex: &Dexel,
    facets: &[Triangle],
) -> Option<String> {
    if facets.is_empty() || !facets_are_the_surface(world) || planned.iter().any(declares_credit) {
        return None;
    }
    // An electrode's burn and a drill's cycle are cut by their own atoms;
    // left out, they can only hide a cut from the patch, never invent one.
    let ops: Vec<SimOp> = planned
        .iter()
        .filter(|p| p.electrode.is_none() && !p.drill)
        .map(|p| SimOp { moves: &p.moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner })
        .collect();
    // `refine_walls` refuses its budget before it touches the verdict.
    refine_walls(dev, dex, facets, &ops).err().map(|e| e.to_string())
}

/// Each part (not a fixture) is a full-fidelity B-rep import.
fn facets_are_the_surface(world: &World) -> bool {
    let parts: Vec<_> = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e)).collect();
    !parts.is_empty()
        && parts
            .iter()
            .all(|(_, e)| crate::brep_faces::of(world, e).is_some() && crate::model_fidelity::chord_of(world, e).is_none())
}

/// An operation whose cut the verdict credits on the coarse columns.
fn declares_credit(p: &Planned) -> bool {
    !p.breaks.is_empty() || p.mark.is_some() || !p.corner_reliefs.is_empty()
}
