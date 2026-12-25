//! Test documents for the crates above `app` (#6895, WP17 of #6875).
//!
//! Provenance: original to this project; the builder-for-tests pattern is
//! general published practice, no vendor library copied.
//!
//! The UI never writes the world ad hoc: geometry, the machine and the
//! units move through commands or a document load. A UI test still needs
//! a document to look at, so it builds one here instead of calling the
//! world-writing helpers (`model::spawn`, `model::set_facets`,
//! `model::set_rev`, `machine::set`, `units::set`) itself. Those helpers
//! can then shrink to `pub(crate)` (WP18, #6897) without a test break: this
//! module lives in `app` and keeps reaching them.
//!
//! Compiled only with the `testkit` feature, which `camcraft-ui` turns on
//! in its `[dev-dependencies]` alone - a release build of the UI does not
//! link it.

use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::Triangle;
use crate::machine::Machine;
use crate::units::Unit;

/// A named model at the origin with no geometry yet.
#[must_use]
pub fn model(world: &World, name: &str) -> Entity {
    crate::model::spawn(world, name)
}

/// A named model at the origin carrying `tris` (revision 1).
#[must_use]
pub fn model_with(world: &World, name: &str, tris: Arc<[Triangle]>) -> Entity {
    let entity = crate::model::spawn(world, name);
    crate::model::set_facets(world, &entity, tris);
    entity
}

/// Land new geometry on a test model; the revision moves by one, as a
/// geometry command would move it.
pub fn land_facets(world: &World, entity: &Entity, tris: Arc<[Triangle]>) {
    crate::model::set_facets(world, entity, tris);
}

/// Pin a test model's revision, as undo or a document load would. Pair it
/// with the facets that revision carried (see [`crate::model::set_rev`]).
pub fn pin_rev(world: &World, entity: &Entity, rev: u64) {
    crate::model::set_rev(world, entity, rev);
}

/// The document's machine, as `LoadMachine` or the project reader sets it.
pub fn machine(world: &World, path: &str, machine: Option<&Machine>) {
    crate::machine::set(world, path, machine);
}

/// The document's unit, as `SetUnits` or a document load sets it.
pub fn units(world: &World, unit: Unit) {
    crate::units::set(world, unit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_with_lands_geometry_at_revision_one() {
        let world = crate::world::new_world();
        let tris: Arc<[Triangle]> = Arc::from(Vec::new());
        let entity = model_with(&world, "part", tris);
        assert_eq!(crate::model::rev_of(&world, &entity), 1);
        pin_rev(&world, &entity, 7);
        assert_eq!(crate::model::rev_of(&world, &entity), 7);
        units(&world, Unit::Inches);
        assert_eq!(crate::units::of(&world), Unit::Inches);
    }
}
