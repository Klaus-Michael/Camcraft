//! SetStock: define or replace the setup's raw-material solid.
//!
//! Parameters are validated and the mesh is resolved at construction, so
//! undo/redo replays a finished world write and malformed stock never enters
//! the history (AGENTS.md: validate early). Stock is stored as parameters on
//! the `StockDef` component; the mirrored `Facets` keep render and pick
//! free of stock-specific paths.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::geometry::{Triangle, normalize_quat};
use crate::model;
use crate::schema::{Facets, GeoSig, Location, Revision, StockDef};
use crate::stock::{self, MAX_STOCK_DIM, StockShape};

pub struct SetStock {
    /// The stock entity resolved at construction. Undo replays against
    /// this name regardless of the active setup.
    stock_name: String,
    shape: StockShape,
    location: Location,
    facets: std::sync::Arc<[Triangle]>,
    /// The copied model's chord error when it was imported coarser than
    /// promised (#1056): the copy holds the same facets, so it carries
    /// the flag itself and keeps it when the model is deleted or renamed.
    coarse_mm: Option<f64>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    /// #1700: the copied model's hole when it was imported incomplete
    /// (`mesh_open`), carried beside the sentinel for the same reason.
    hole: Option<String>,
    /// Stock's state before this command; `None` means the command creates
    /// the stock entity, so its inverse removes it.
    prev: Option<Prev>,
    /// #1094: any new stock - another shape, or the same model again -
    /// drops the raw-stock-only mark; only undo brings it back.
    marks: super::stock_source_only::MarkDrops,
}

/// The stock's prior state, including its saved geometry revision.
struct Prev {
    shape: StockShape,
    location: Option<Location>,
    facets: Option<std::sync::Arc<[Triangle]>>,
    revision: Option<Revision>,
    coarse_mm: Option<f64>,
    hole: Option<String>,
    file_tolerance: bool,
    coarse_cause: crate::schema::CoarseCause,
    copied: bool,
}

impl SetStock {
    /// Validates against the world now. `location` places the stock; for
    /// `FromModel`, an identity `location` means "adopt the source's
    /// placement" so the copy sits exactly on the model it came from.
    pub fn new(world: &World, shape: StockShape, location: Location) -> Result<Self, CommandError> {
        let active = crate::setup::active(world);
        let stock_name = crate::setup::stock_entity_name(world, active.as_deref());
        Self::prepare(world, stock_name, active.as_deref(), shape, location)
    }

    /// Prepare block stock for a setup that has not been created yet.
    pub(super) fn for_planned_block(
        world: &World,
        stock_name: &str,
        [dx, dy, dz]: [f64; 3],
        location: Location,
    ) -> Result<Self, CommandError> {
        Self::prepare(
            world,
            stock_name.to_owned(),
            None,
            StockShape::Box { dx, dy, dz },
            location,
        )
    }

    fn prepare(
        world: &World,
        stock_name: String,
        setup: Option<&str>,
        shape: StockShape,
        location: Location,
    ) -> Result<Self, CommandError> {
        if model::find_by_name(world, &stock_name).is_none()
            && !model::name_is_free(world, &stock_name)
        {
            return Err(CommandError::NameConflict(stock_name));
        }
        if !shape.is_sane() {
            return Err(CommandError::Invalid(format!(
                "stock parameters must be finite and positive: {shape:?}"
            )));
        }
        if !shape.is_bounded() {
            let u = crate::units::of(world);
            return Err(CommandError::Invalid(format!(
                "stock dimensions exceed {} {}",
                crate::units::len(MAX_STOCK_DIM, u, 0),
                u.suffix()
            )));
        }
        let mut location = location;
        location.rot = normalize_quat(location.rot)
            .ok_or_else(|| CommandError::Invalid("stock rotation is not a quaternion".into()))?;
        if !location.pos.is_finite() {
            return Err(CommandError::Invalid("stock placement must be finite".into()));
        }

        let (coarse_mm, hole) = match &shape {
            StockShape::FromModel { source } => (
                crate::model_fidelity::chord_behind(world, source),
                crate::mesh_open::hole_behind(world, source),
            ),
            _ => (None, None),
        };
        let (file_tolerance, coarse_cause) = match &shape {
            StockShape::FromModel { source } => (
                crate::model_fidelity::file_tolerance_behind(world, source),
                crate::model_fidelity::cause_behind(world, source),
            ),
            _ => (false, crate::schema::CoarseCause::General),
        };
        let facets = match &shape {
            StockShape::FromModel { source } => {
                if *source == stock_name {
                    return Err(CommandError::Invalid(
                        "stock cannot be made from itself".into(),
                    ));
                }
                let Some(entity) = model::find_by_name(world, source) else {
                    return Err(CommandError::NotFound(source.clone()));
                };
                if model::is_wcs(world, &entity) {
                    return Err(CommandError::Invalid(format!(
                        "'{source}' is a work offset, not a solid"
                    )));
                }
                let tris = model::facets_of(world, &entity)
                    .filter(|f| !f.is_empty())
                    .ok_or_else(|| {
                        CommandError::Invalid(format!("'{source}' has no geometry for stock"))
                    })?;
                if location == Location::default() {
                    // Copy the source's placement too: same facets, same spot -
                    // the spot the setup holds it at (#326's part alignment).
                    location = crate::setup_align::pose_in(world, &entity, setup)
                        .unwrap_or_default();
                }
                tris
            }
            other => stock::stock_mesh(other)
                .ok_or_else(|| CommandError::Invalid("stock meshing failed".into()))?
                .into(),
        };

        let prev = match model::find_by_name(world, &stock_name) {
            Some(entity) => {
                let prev_shape = model::stock_def_of(world, &entity).ok_or_else(|| {
                    CommandError::Invalid(format!(
                        "an entity named '{stock_name}' exists but is not stock"
                    ))
                })?;
                Some(Prev {
                    shape: prev_shape,
                    location: model::transform_of(world, &entity),
                    facets: model::facets_of(world, &entity),
                    revision: entity.entity_view(world).try_get::<&Revision>(|r| *r),
                    coarse_mm: crate::model_fidelity::chord_of(world, &entity),
                    hole: crate::mesh_open::hole_of(world, &entity),
                    file_tolerance: crate::model_fidelity::file_tolerance_of(world, &entity),
                    coarse_cause: crate::model_fidelity::cause_of(world, &entity),
                    copied: entity
                        .entity_view(world)
                        .has(crate::schema::CopiedStock),
                })
            }
            None => None,
        };
        Ok(SetStock {
            marks: super::stock_source_only::MarkDrops::of_stock(world, &stock_name),
            stock_name,
            shape,
            location,
            facets,
            coarse_mm,
            file_tolerance,
            coarse_cause,
            hole,
            prev,
        })
    }
}

impl Command for SetStock {
    fn apply(&self, world: &World) {
        // Pure world write from stored fields: idempotent under redo.
        let entity = match model::find_by_name(world, &self.stock_name) {
            Some(entity) => entity,
            None => model::spawn(world, &self.stock_name),
        };
        model::set_transform(world, &entity, self.location);
        model::set_facets(world, &entity, self.facets.clone());
        entity.entity_view(world).remove(world.component::<GeoSig>());
        crate::model_fidelity::set_with_reason(world, &entity, self.coarse_mm, self.file_tolerance, self.coarse_cause);
        crate::mesh_open::set(world, &entity, self.hole.as_deref());
        entity
            .entity_view(world)
            .set(StockDef { shape: self.shape.clone() });
        entity
            .entity_view(world)
            .remove(world.component::<crate::schema::CopiedStock>());
        self.marks.write(world, true);
    }

    fn invert(&self, world: &World) {
        let Some(entity) = model::find_by_name(world, &self.stock_name) else {
            return; // already undone (idempotent undo path)
        };
        match &self.prev {
            Some(prev) => {
                let view = entity.entity_view(world);
                match prev.location {
                    Some(location) => {
                        view.set(location);
                    }
                    None => {
                        view.remove(world.component::<Location>());
                    }
                }
                match &prev.facets {
                    Some(facets) => model::set_facets(world, &entity, facets.clone()),
                    None => {
                        view.remove(world.component::<Facets>());
                    }
                }
                match prev.revision {
                    Some(revision) => model::set_rev(world, &entity, revision.0),
                    None => {
                        view.remove(world.component::<Revision>());
                    }
                }
                view.remove(world.component::<GeoSig>());
                crate::model_fidelity::set_with_reason(world, &entity, prev.coarse_mm, prev.file_tolerance, prev.coarse_cause);
                crate::mesh_open::set(world, &entity, prev.hole.as_deref());
                view.set(StockDef { shape: prev.shape.clone() });
                if prev.copied {
                    view.add(crate::schema::CopiedStock);
                } else {
                    view.remove(world.component::<crate::schema::CopiedStock>());
                }
            }
            None => model::remove(world, &entity), // we created it
        }
        self.marks.write(world, false);
    }
}
