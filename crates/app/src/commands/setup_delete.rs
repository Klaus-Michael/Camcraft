//! Setup deletion and its guards, split from commands::setup (#398).
//! Provenance: our own design over general re-clamp practice; no vendor implementation inspected.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::DeleteEntity;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{STOCK_NAME, SetupDef, LEGACY_WCS_NAMES};
use crate::setup;

/// Delete a setup, its private furniture, and its claim on the program.
/// Refused while any operation still machines in it.
pub struct DeleteSetup {
    name: String,
    def: SetupDef,
    /// Furniture that goes with the setup: entities this setup alone
    /// names. Shared legacy names (`Stock`, `G54`..) and anything
    /// another setup points at are NOT deleted.
    stock: Option<Box<DeleteEntity>>,
    /// The owned WCS: its name, placement and (#1720) flipped axes.
    wcs: Option<Box<DeleteEntity>>,
    prev_active: Option<String>,
}

impl DeleteSetup {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, name)
            .ok_or_else(|| CommandError::NotFound(name.to_string()))?;
        let def = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.clone())
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a setup")))?;
        // Refusal: an operation that would orphan its own program
        // position. `belongs` is the single predicate the order law uses.
        // #155: a Pause / Home entry of its list holds it the same way.
        for (op_name, op_e) in crate::program_entry::sequence(world) {
            let declared = crate::program_entry::declared_setup(world, &op_e);
            if setup::belongs(world, declared.as_deref(), name) {
                return Err(CommandError::Invalid(format!(
                    "'{op_name}' machines in '{name}' - move or delete it first"
                )));
            }
        }
        // #316: a setup placed relative to this one would lose the setup
        // its edits follow - refused by name, like an operation.
        // #1862: a DXF profile lies on this setup's stock - it is not
        // deleted with the setup behind the user's back.
        if let Some(profile) = crate::sketch::placed_in(world, Some(name)).first() {
            return Err(CommandError::Invalid(format!(
                "the DXF profile '{profile}' is placed in '{name}' - delete it first"
            )));
        }
        if let Some(child) = crate::setup_relative::dependents(world, name).first() {
            return Err(CommandError::Invalid(format!(
                "'{child}' is placed relative to '{name}' - unlink it first"
            )));
        }
        let owned = |n: &str| {
            n != STOCK_NAME
                && !LEGACY_WCS_NAMES.contains(&n)
                && !setup::is_furniture_of_other(world, n, name)
        };
        // Reuse the full entity snapshots. A second stock snapshot missed
        // the datum-copy marker, raw stock marks and exact geometry revision.
        let stock = if owned(&def.stock) && model::find_by_name(world, &def.stock).is_some_and(|e| model::is_stock(world, &e)) {
            Some(Box::new(DeleteEntity::new(world, &def.stock)?))
        } else {
            None
        };
        let wcs = if owned(&def.wcs) && model::find_by_name(world, &def.wcs).is_some_and(|e| model::is_wcs(world, &e)) {
            Some(Box::new(DeleteEntity::new(world, &def.wcs)?))
        } else {
            None
        };
        Ok(DeleteSetup {
            name: name.to_string(),
            def,
            stock,
            wcs,
            prev_active: setup::active(world),
        })
    }
}

impl Command for DeleteSetup {
    fn apply(&self, world: &World) {
        for furniture in [&self.stock, &self.wcs].into_iter().flatten() {
            furniture.apply(world);
        }
        if let Some(e) = model::find_by_name(world, &self.name) {
            model::remove(world, &e);
        }
        // The active-setup singleton is left pointing where it pointed:
        // `setup::active`'s existence fallback makes a deleted name read
        // as the first remaining setup, exactly the law.
    }

    fn invert(&self, world: &World) {
        let entity = model::spawn(world, &self.name);
        entity.entity_view(world).set(self.def.clone());
        for furniture in [&self.wcs, &self.stock].into_iter().flatten() {
            furniture.invert(world);
        }
        setup::set_active(world, self.prev_active.clone());
    }
}
