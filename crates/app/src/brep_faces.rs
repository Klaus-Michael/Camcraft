//! The B-rep face table of a STEP model (#6594): the exact surface of each
//! facet's face and the exact curve of each edge (`geometry::brep_faces`),
//! held beside the facets in the world. The hole centres read it (S2), and
//! the exact chamfer and trace rides read it through [`read_of`] (S3a).
//!
//! Provenance: our own ECS helper in the `source_faces` pattern (#3915). No
//! HSMWorks material consulted.
//!
//! ## The law here
//!
//! - Only the commands that land facets on a model write it (the import,
//!   `UpdateModel`, the duplicate, the undo of a delete), after the facets
//!   and their revision are landed.
//! - It is read only at the revision and the facet count it was landed
//!   with. Any other landing (a repair, an update from a file that is not
//!   STEP, a rebuilt vise) makes it stale, and [`of`] then gives none: a
//!   table never speaks for other facets.
//! - A table that does not tile the facets is never stored: it is dropped
//!   with a logged note.
//! - The project file saves it as the optional key `brep_faces` (no version
//!   step) and lands it at load after the facets, only if it tiles them, its
//!   lists hold together, its chord is not coarser than the model's, and
//!   every vertex lies on its face (`project::brep_faces_dto`). A file
//!   without the key, or with a key that fails, opens with no table.

use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::geometry::brep_faces::BrepFaces as Table;
use crate::model;
use crate::schema::BrepFaces;

thread_local! {
    static VALIDATED: model::tiling::Cache<Table> = const { std::cell::RefCell::new(Vec::new()) };
}

fn tiles(record: &Arc<Table>, len: usize) -> bool {
    VALIDATED.with(|cache| model::tiling::valid(cache, record, len, Table::tiles))
}

/// Land or clear the face table of `entity`'s facets. Call it after
/// `model::set_facets` and any `model::set_rev`: the table keeps the
/// revision and the facet count that stand now. A table that does not tile
/// the facets is dropped with a logged note; `None` clears it.
pub fn set(world: &World, entity: &Entity, table: Option<&Arc<Table>>) {
    land(world, entity, table, false);
}

/// [`set`] for a table that the STEP reader made in this session
/// (`ImportModel`, `UpdateModel`): the only landing that an exact ride may
/// trust ([`read_of`]). A table from a project file, a copy or an undo is
/// landed with [`set`]: it serves every readout, and no ride.
pub(crate) fn set_read(world: &World, entity: &Entity, table: Option<&Arc<Table>>) {
    land(world, entity, table, true);
}

fn land(world: &World, entity: &Entity, table: Option<&Arc<Table>>, read: bool) {
    let view = entity.entity_view(world);
    let len = model::facets_of(world, entity).map_or(0, |f| f.len());
    match table {
        Some(t) if t.tiles(len) => {
            view.set(BrepFaces {
                rev: model::rev_of(world, entity),
                len,
                table: Arc::clone(t),
                read: read.then(|| t.digest()),
            });
        }
        Some(t) => {
            tracing::warn!(
                "model B-rep faces: {} ranges do not tile its {len} facets; the face table is dropped",
                t.ranges.len()
            );
            view.remove(world.component::<BrepFaces>());
        }
        None => {
            view.remove(world.component::<BrepFaces>());
        }
    }
}

/// The face table of `entity`'s facets as they stand now, or none: none was
/// landed, or other facets landed since (the revision or the facet count
/// moved).
#[must_use]
pub fn of(world: &World, entity: &Entity) -> Option<Arc<Table>> {
    let rev = model::rev_of(world, entity);
    let len = model::facets_of(world, entity).map_or(0, |f| f.len());
    entity
        .entity_view(world)
        .try_get::<&BrepFaces>(|s| (s.rev == rev && s.len == len && tiles(&s.table, len)).then(|| Arc::clone(&s.table)))
        .flatten()
}

/// [`of`] with the table's digest, only for a table that was read from a
/// STEP file in this session ([`set_read`]): what a project file says about
/// an edge never reaches a ride (#6594 S3a).
#[must_use]
pub fn read_of(world: &World, entity: &Entity) -> Option<(Arc<Table>, u64)> {
    let digest = entity.entity_view(world).try_get::<&BrepFaces>(|s| s.read).flatten()?;
    of(world, entity).map(|t| (t, digest))
}
