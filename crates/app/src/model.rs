//! Entity helpers over the schema components. The only place outside
//! commands/systems that touches flecs gets/sets, so the UI layer can stay
//! inside its layering rules (ui -> app -> flecs).
//!
//! `Entity` in flecs_ecs is a bare id; every verb goes through an
//! `EntityView` borrowed from the world, which is why each helper takes
//! `world` explicitly.

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{
    IDENTITY_Q, Point3, Triangle, is_unit_quat, normalize_quat,
};
use crate::schema::{
    Facets, Location, Name, Operation, OperationMeta, StockDef, ToolDef, Toolpath, Wcs,
};
use crate::stock::StockShape;

mod chain_memo;
mod facet_key;
mod face_memo;
mod patch_memo;
mod geometry;
pub(crate) use geometry::remember_features;
mod spatial;
pub(crate) mod tiling;
mod toolpath;
mod tool_attachment;
mod world_rev;

pub use chain_memo::{chain_index_in, chain_walks, resolve_chain, resolve_chain_in};
pub use face_memo::face_ids;
pub(crate) use facet_key::facet_key;
pub use patch_memo::{patch_builds, patch_rings, patches};
pub use world_rev::{geometry_revision, model_revision};
pub use spatial::{
    anchor_point, entity_world_aabb, solid_world_aabb, solid_world_radius_about, stock_world_aabb,
    stock_world_aabb_for, world_facets,
};
pub use toolpath::toolpath_nonempty;
pub use tool_attachment::{ToolAttachment, tool_attachment_of};
pub use geometry::{feature_digests, features_of, features_of_local, features_of_shared, geometry_signature};
use crate::tools::Tool;

/// Create a named model entity at the origin with no geometry yet.
#[must_use]
pub fn spawn(world: &World, name: &str) -> Entity {
    world_rev::entity_moved();
    *world
        .entity()
        .set(Name(name.to_string()))
        .set(Location::default())
}

/// Land geometry on an entity - the ONLY writer of `Facets` (M5.3 A).
/// Every landing moves the revision counter and drops the geometry
/// signature memo in the same step. The counter alone is no key: undo
/// pins it back, and the next edit counts up to a number that other
/// bytes had (#7462). Commands that restore a past
/// revision pin it right back via [`set_rev`], paired with the exact
/// bytes that revision carried.
pub fn set_facets(world: &World, entity: &Entity, tris: std::sync::Arc<[Triangle]>) {
    world_rev::facet_landed();
    let view = entity.entity_view(world);
    view.set(Facets { tris });
    view.remove(world.component::<crate::schema::GeoSig>());
    let next = rev_of(world, entity).saturating_add(1);
    view.set(crate::schema::Revision(next));
}

/// Set the translation half of the placement, keeping any existing rotation.
pub fn set_location(world: &World, entity: &Entity, p: Point3) {
    let rot = entity
        .entity_view(world)
        .try_get::<&Location>(|l| l.rot)
        .unwrap_or(IDENTITY_Q);
    entity.entity_view(world).set(Location { pos: p, rot });
}

/// Set the full rigid placement. Normalizes the quaternion at this single
/// write chokepoint: a zero or non-finite `rot` (a hand-edited file, a bad
/// parameter) becomes identity with a logged diagnostic, never NaN geometry
/// (Prime Directive).
pub fn set_transform(world: &World, entity: &Entity, mut loc: Location) {
    match normalize_quat(loc.rot) {
        Some(q) => loc.rot = q,
        None => {
            tracing::warn!(
                "model: rotation {:?} is not a usable quaternion; using identity",
                loc.rot
            );
            loc.rot = IDENTITY_Q;
        }
    }
    entity.entity_view(world).set(loc);
}

/// Put back a placement read from a project file. A rotation that is already
/// unit to rounding keeps its exact bits: a second re-scale can move it one
/// bit, and the stamps digest the bits (#5787). Any other rotation goes
/// through [`set_transform`].
pub fn restore_transform(world: &World, entity: &Entity, loc: Location) {
    if is_unit_quat(loc.rot) {
        entity.entity_view(world).set(loc);
    } else {
        set_transform(world, entity, loc);
    }
}

/// Delete an entity; Rust-owned components free via flecs's drop hooks.
pub fn remove(world: &World, entity: &Entity) {
    world_rev::entity_moved();
    entity.entity_view(world).destruct();
}

/// The shared read: an `Arc` bump, never a copy - a 10M-triangle model
/// read per frame costs a refcount (M5.3 E). Deref it to `&[Triangle]`
/// at any kernel seam.
#[must_use]
pub fn facets_of(world: &World, entity: &Entity) -> Option<std::sync::Arc<[Triangle]>> {
    entity.entity_view(world).try_get::<&Facets>(|f| f.tris.clone())
}

/// Translation only - the common read for position-oriented code. Use
/// [`transform_of`] when orientation matters (render, pick, serialization).
#[must_use]
pub fn location_of(world: &World, entity: &Entity) -> Option<Point3> {
    entity.entity_view(world).try_get::<&Location>(|l| l.pos)
}

#[must_use]
pub fn transform_of(world: &World, entity: &Entity) -> Option<Location> {
    entity.entity_view(world).try_get::<&Location>(|l| *l)
}

thread_local! {
    /// Name lookups made on this thread. A lookup walks every named
    /// entity, so it is the unit a frame-cost or pick-cost test counts
    /// (#7693: Select all pays one per pick, never one per candidate per
    /// pick).
    static NAME_SCANS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many name lookups [`find_by_name`] ran on this thread.
#[must_use]
pub fn name_scans() -> u64 {
    NAME_SCANS.with(std::cell::Cell::get)
}

/// Resolve an entity by its `Name` component (commands reference entities by
/// name so they stay invertible across undo/redo entity re-creation).
#[must_use]
pub fn find_by_name(world: &World, name: &str) -> Option<Entity> {
    NAME_SCANS.with(|n| n.set(n.get().saturating_add(1)));
    let mut found = None;
    world.each_entity::<&Name>(|e, n| {
        if n.0 == name {
            found = Some(*e);
        }
    });
    found
}

/// A fresh stable entity key must not shadow an existing entity, a
/// model-group display label or a geometry label (#5985). Load and undo
/// restore names through [`spawn`], while every fresh-name constructor
/// must use this door;
/// otherwise a later project save refuses the duplicate name.
#[must_use]
pub fn name_is_free(world: &World, name: &str) -> bool {
    find_by_name(world, name).is_none()
        && !crate::model_group::groups(world)
            .iter()
            .any(|(_, group)| group.label == name)
        && !crate::shared_geometry::geometries(world)
            .iter()
            .any(|(_, def)| def.label == name)
}

/// Optional presentation data; old documents and test worlds use defaults.
#[must_use]
pub fn operation_meta_of(world: &World, entity: &Entity) -> OperationMeta {
    entity.entity_view(world).try_get::<&OperationMeta>(Clone::clone).unwrap_or_default()
}

/// The name shown to people, separate from the stable entity key.
#[must_use]
pub fn operation_label(world: &World, key: &str, entity: &Entity) -> String {
    operation_meta_of(world, entity).label.unwrap_or_else(|| key.to_owned())
}

/// `operation_label` for an entity held across frames: `None` once it is
/// deleted, so a reader never touches a dead entity (#2257).
#[must_use]
pub fn live_operation_label(world: &World, key: &str, entity: &Entity) -> Option<String> {
    world.is_alive(*entity).then(|| operation_label(world, key, entity))
}

/// All named entities, sorted by name - the serializer's iteration order.
#[must_use]
pub fn named_entities(world: &World) -> Vec<(String, Entity)> {
    let mut out: Vec<(String, Entity)> = Vec::new();
    world.each_entity::<&Name>(|e, n| {
        out.push((n.0.clone(), *e));
    });
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The named entities that are models - the user's parts. Stock and WCS
/// entities are setup furniture and live in the Setup pane; tools and
/// operations are CAM data; so the tree, the GPU part list and "fit to
/// models" must skip all of them.
#[must_use]
pub fn model_entities(world: &World) -> Vec<(String, Entity)> {
    named_entities(world)
        .into_iter()
        .filter(|(_, e)| is_model(world, e))
        .collect()
}

/// Is this named entity one of the user's parts - not stock, not a WCS
/// slot, not a tool, not an operation. The kind test behind [`model_entities`]
/// and the re-import routing in the UI (a name that lands on setup
/// furniture is a conflict, never an overwrite).
#[must_use]
pub fn is_model(world: &World, entity: &Entity) -> bool {
    !is_stock(world, entity)
        && !is_wcs(world, entity)
        && !is_tool(world, entity)
        && !is_operation(world, entity)
        && !is_setup(world, entity)
        && !crate::program_entry::is_entry(world, entity) // #155
        && !crate::sketch::is_sketch(world, entity) // #1862: a DXF profile is not a model
        && !crate::pattern_folder::is_pattern(world, entity) // #3012: a folder is a list row
        && !crate::model_group::is_group(world, entity) // #4596: a browser group is not a body
        && !crate::shared_geometry::is_geometry(world, entity) // #5985: a pick list is not a body
}

/// The model's geometry revision counter (M3.1): `0` for an entity that
/// never had the component (a spawned-empty model, a pre-v20 project file).
#[must_use]
pub fn rev_of(world: &World, entity: &Entity) -> u64 {
    entity
        .entity_view(world)
        .try_get::<&crate::schema::Revision>(|r| r.0)
        .unwrap_or(0)
}

/// Pin a geometry revision counter (commands only, per AGENTS.md: the UI
/// and systems never write fields ad hoc). A pin REPLACES the landing
/// counter, so it must land together with the exact facets that value
/// carried when it was current - undo restores both sides, the loader
/// replays what the file remembered. A bare pin with foreign geometry
/// would give a derived record a reused key; the pairing is the law.
pub fn set_rev(world: &World, entity: &Entity, rev: u64) {
    world_rev::facet_landed();
    entity.entity_view(world).set(crate::schema::Revision(rev));
}

#[must_use]
pub fn is_stock(world: &World, entity: &Entity) -> bool {
    entity.entity_view(world).try_get::<&StockDef>(|_| ()).is_some()
}

#[must_use]
pub fn is_wcs(world: &World, entity: &Entity) -> bool {
    entity.entity_view(world).has(Wcs)
}

/// The stock parameters of this entity, if it is the stock solid.
#[must_use]
pub fn stock_def_of(world: &World, entity: &Entity) -> Option<StockShape> {
    entity.entity_view(world).try_get::<&StockDef>(|s| s.shape.clone())
}

#[must_use]
pub fn is_tool(world: &World, entity: &Entity) -> bool {
    entity.entity_view(world).try_get::<&ToolDef>(|_| ()).is_some()
}

/// The current name of a tool that may have been renamed or deleted.
#[must_use]
pub fn live_tool_name(world: &World, entity: &Entity) -> Option<String> {
    if !world.is_alive(*entity) || !is_tool(world, entity) {
        return None;
    }
    name_of(world, entity)
}

#[must_use]
pub fn is_operation(world: &World, entity: &Entity) -> bool {
    entity.entity_view(world).try_get::<&Operation>(|_| ()).is_some()
}

/// A setup entity (M3.2 stage A): the third kind of CAM data - setup
/// furniture, never a model, never a browser geometry row.
#[must_use]
pub fn is_setup(world: &World, entity: &Entity) -> bool {
    entity
        .entity_view(world)
        .try_get::<&crate::schema::SetupDef>(|_| ())
        .is_some()
}

/// Is this entity a FIXTURE (M3.2 stage B)? The tag rides a model - a
/// fixture has no kind of its own, so this is a marker test, not a
/// `is_*` kind: `is_setup` and friends decide what an entity IS, this
/// says what a model additionally means to the collision checker.
#[must_use]
pub fn is_fixture(world: &World, entity: &Entity) -> bool {
    entity
        .entity_view(world)
        .try_get::<&crate::schema::FixtureDef>(|_| ())
        .is_some()
}

/// The tool definition, if this entity is a tool.
#[must_use]
pub fn tool_of(world: &World, entity: &Entity) -> Option<Tool> {
    entity.entity_view(world).try_get::<&ToolDef>(|t| t.tool.clone())
}

/// The tool's own controller number (#221), if one was set. `None` both
/// for an unnumbered tool and for a non-tool; `tool_numbers` decides what
/// an unnumbered tool posts as.
#[must_use]
pub fn tool_number_of(world: &World, entity: &Entity) -> Option<u32> {
    entity
        .entity_view(world)
        .try_get::<&ToolDef>(|t| t.number)
        .flatten()
}

/// The operation definition, if this entity is an operation.
#[must_use]
pub fn operation_of(world: &World, entity: &Entity) -> Option<Operation> {
    entity.entity_view(world).try_get::<&Operation>(|o| o.clone())
}

/// The entity's name, if it wears one. The cheap inverse of
/// `find_by_name`, for code holding an entity that needs to speak of
/// it the way commands do.
#[must_use]
pub fn name_of(world: &World, entity: &Entity) -> Option<String> {
    entity.entity_view(world).try_get::<&Name>(|n| n.0.clone())
}

/// The cached path and its warnings, if this operation has been generated.
#[must_use]
pub fn toolpath_of(world: &World, entity: &Entity) -> Option<Toolpath> {
    entity.entity_view(world).try_get::<&Toolpath>(|t| t.clone())
}

/// Read the cached path in place - [`toolpath_of`] without the clone,
/// for per-frame readers (#2201: an 8000-move path cloned per frame per
/// reader cost the UI whole milliseconds). `None` when not generated.
pub fn with_toolpath<R>(world: &World, entity: &Entity, f: impl FnOnce(&Toolpath) -> R) -> Option<R> {
    entity.entity_view(world).try_get::<&Toolpath>(f)
}

/// Is there a cached path here at all - [`toolpath_of`]'s cheap cousin
/// for enable-gates that must not clone every path per frame.
#[must_use]
pub fn has_toolpath(world: &World, entity: &Entity) -> bool {
    entity
        .entity_view(world)
        .try_get::<&Toolpath>(|_| ())
        .is_some()
}

/// Destruct every named entity and detach its stock chain (new/open document).
pub fn clear_named(world: &World) {
    crate::rest::reset_stock_chain(world);
    for (_, entity) in named_entities(world) {
        remove(world, &entity);
    }
}
