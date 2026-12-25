//! SetWcsOrigin: place the active setup's one work coordinate system
//! (#342) - its origin and orientation.
//!
//! A setup has exactly one WCS; which `G54`..`G59` word the post writes
//! for it is the setup's label (`SetSetupWorkOffset`), never chosen here.
//! The `Wcs` tag distinguishes the entity from a model that happens to
//! share the name. Provenance: published G-code standards (RS-274 / ISO
//! 6983 work-offset semantics) and our own design notes only.

use flecs_ecs::prelude::World;

use crate::commands::setup_wcs_pivot::write as write_pivot;
use crate::commands::{Command, CommandError};
use crate::geometry::{Point3, normalize_quat};
use crate::model;
use crate::posting::swing_pivot;
use crate::schema::{Location, Wcs};

pub struct SetWcsOrigin {
    /// The entity this command places - the active setup's WCS at
    /// construction time (`G54` in a document without setups,
    /// `Setup2/WCS` when the active setup owns its own). The G-code word
    /// is never stored here: it is the setup's label at post time.
    entity_name: String,
    location: Location,
    /// The previous placement, if the entity existed. An existing WCS
    /// without a placement is distinct from a WCS created by this edit.
    prev: Option<Option<Location>>,
    /// Each setup on this WCS that states `wcs_from_pivot` (#5455):
    /// (setup, figure before, figure after). The figure is the origin less
    /// the pivot, so a moved origin restates it by the same delta and the
    /// physical pivot stays where the machine has it.
    pivots: Vec<KeptPivot>,
}

/// (setup, figure before, figure after) of one restated `wcs_from_pivot`.
type KeptPivot = (String, [f64; 3], [f64; 3]);

impl SetWcsOrigin {
    /// Validates against the world now: a finite rigid transform and no
    /// name collision with a model (AGENTS.md: validate early, never fail
    /// deep).
    pub fn new(world: &World, location: Location) -> Result<Self, CommandError> {
        let active = crate::setup::active(world);
        Self::for_setup(world, active.as_deref(), location)
    }

    /// The entity this command places.
    #[must_use]
    pub fn entity_name(&self) -> &str {
        &self.entity_name
    }

    /// Place a NAMED setup's WCS (#771): the same validation as
    /// [`SetWcsOrigin::new`], but the setup is named rather than the
    /// active one - the Setups pages place each setup's origin from
    /// its own rows. `None` resolves to the first or implicit setup.
    pub fn for_setup(
        world: &World,
        setup: Option<&str>,
        location: Location,
    ) -> Result<Self, CommandError> {
        let label = crate::setup::wcs_label(world, setup);
        let entity_name = crate::setup::wcs_entity_name(world, setup);
        let location = Self::normalized_pose(&label, location)?;
        let prev = Self::previous(world, &entity_name)?;
        let pivots = Self::kept_pivots(world, &entity_name, prev, location.pos)?;
        Ok(Self { entity_name, location, prev, pivots })
    }

    /// Place the NAMED setup's WCS at `location` as a move (#6883): the
    /// origin it already holds is refused by name, so a placement that
    /// changes nothing never lands as an undo step. Each front end that
    /// places a setup origin (`place_setup_origin`) builds this one.
    pub fn moved_for_setup(world: &World, setup: &str, location: Location) -> Result<Self, CommandError> {
        let held = crate::setup::wcs_entity(world, Some(setup)).and_then(|e| model::transform_of(world, &e));
        if held == Some(location) {
            return Err(CommandError::Needs(format!("setup '{setup}' already holds that origin")));
        }
        Self::for_setup(world, Some(setup), location)
    }

    /// Prepare a translation of a WCS named by the setup being created.
    /// Use the current orientation (or identity), with the same pose
    /// normalization as the existing editor's origin placement.
    pub(super) fn for_planned_origin(
        world: &World,
        entity_name: &str,
        label: &str,
        pos: Point3,
    ) -> Result<Self, CommandError> {
        let prev = Self::previous(world, entity_name)?;
        let location = Location { pos, ..prev.flatten().unwrap_or_default() };
        let location = Self::normalized_pose(label, location)?;
        let pivots = Self::kept_pivots(world, entity_name, prev, location.pos)?;
        Ok(Self { entity_name: entity_name.to_owned(), location, prev, pivots })
    }

    /// Restate the `wcs_from_pivot` of each setup placed by this WCS so
    /// that `origin - figure` (the pivot, `posting::swing_pivot::about`)
    /// does not move with the origin. A WCS without a placement reads as
    /// the document origin there, so the delta starts from zero. A figure
    /// the move would push out of range is refused by setup name now.
    fn kept_pivots(
        world: &World,
        entity_name: &str,
        prev: Option<Option<Location>>,
        next: Point3,
    ) -> Result<Vec<KeptPivot>, CommandError> {
        let old = prev.flatten().map_or(Point3::new(0.0, 0.0, 0.0), |l| l.pos);
        let delta = [next.x - old.x, next.y - old.y, next.z - old.z];
        let mut kept = Vec::new();
        for name in crate::setup::names(world) {
            let Some(figure) = crate::setup::def_of(world, &name).and_then(|d| d.wcs_from_pivot) else {
                continue;
            };
            if crate::setup::wcs_entity_name(world, Some(&name)) != entity_name {
                continue;
            }
            let moved = [figure[0] + delta[0], figure[1] + delta[1], figure[2] + delta[2]];
            if moved == figure {
                continue;
            }
            if let Some(why) = swing_pivot::invalid(Some(moved)) {
                return Err(CommandError::Invalid(format!(
                    "setup '{name}': moving its WCS origin keeps the rotary pivot in place, but then {why}"
                )));
            }
            kept.push((name, figure, moved));
        }
        Ok(kept)
    }

    fn normalized_pose(label: &str, mut location: Location) -> Result<Location, CommandError> {
        if !location.rot.iter().all(|v| v.is_finite()) {
            return Err(CommandError::Invalid(format!(
                "{label}: rotation must be finite (check the angle inputs)"
            )));
        }
        let rot = normalize_quat(location.rot).ok_or_else(|| {
            CommandError::Invalid(format!("{label}: rotation is degenerate (zero norm)"))
        })?;
        if !location.pos.is_finite() {
            return Err(CommandError::Invalid(format!("{label}: origin must be finite")));
        }
        // The editor validated and normalized at construction, then
        // model::set_transform normalized again. Store that same pose
        // for both entry points. Undo restores the snapshot directly.
        location.rot = normalize_quat(rot).ok_or_else(|| {
            CommandError::Invalid(format!("{label}: rotation is degenerate (zero norm)"))
        })?;
        Ok(location)
    }

    fn previous(world: &World, entity_name: &str) -> Result<Option<Option<Location>>, CommandError> {
        match model::find_by_name(world, entity_name) {
            Some(entity) => {
                if !model::is_wcs(world, &entity) {
                    return Err(CommandError::NameConflict(entity_name.to_owned()));
                }
                Ok(Some(model::transform_of(world, &entity)))
            }
            None if !model::name_is_free(world, entity_name) => {
                Err(CommandError::NameConflict(entity_name.to_owned()))
            }
            None => Ok(None),
        }
    }
}

/// Which box point names the origin (#771): the min corner or the
/// centre - the two readings a shop takes off a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxPoint {
    Corner,
    Centre,
}

impl BoxPoint {
    /// The short label the UI shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            BoxPoint::Corner => "corner",
            BoxPoint::Centre => "centre",
        }
    }
}

/// Where a setup's WCS origin is placed from (#771): a picked vertex,
/// or a box reading - the parts' bounds or the setup's stock.
#[derive(Clone, Debug, PartialEq)]
pub enum OriginAt {
    /// A picked vertex, world-placed.
    Vertex(crate::operation::GeoSel),
    /// The parts' bounds in this setup's frame.
    ModelBox(BoxPoint),
    /// The setup's stock bounds.
    StockBox(BoxPoint),
}

/// Resolve `at` to the origin point for `setup`, keeping the WCS's
/// current rotation (the frame comes from the plane side, #771; the
/// point only moves the origin). Refused by name, never a guessed
/// point.
pub fn place_setup_origin(world: &World, setup: &str, at: &OriginAt) -> Result<Location, CommandError> {
    let label = crate::setup::wcs_label(world, Some(setup));
    let wcs = crate::setup::wcs_entity_name(world, Some(setup));
    let rot = model::find_by_name(world, &wcs)
        .and_then(|e| model::transform_of(world, &e))
        .map(|l| l.rot)
        .unwrap_or_else(|| Location::default().rot);
    let pos = match at {
        OriginAt::Vertex(g) => crate::pick::align::vertex_with_pose(world, g, |world, entity| {
            crate::setup_align::pose_in(world, entity, Some(setup))
        }).map_err(CommandError::Invalid),
        OriginAt::ModelBox(point) => box_point(
            crate::setup_align::solid_aabb_in(world, Some(setup)),
            *point,
            "there is no model to read a box from - import one first",
        ),
        OriginAt::StockBox(point) => {
            // #8438: a carried stock's corner is the material that is left.
            let empty = format!("setup '{setup}' has no stock placed - place one on the Stock page");
            let b = crate::stock_corner::measure(world, Some(setup), &empty).map_err(CommandError::Invalid)?;
            box_point(Some(b), *point, &empty)
        }
    }?;
    let pos = crate::geometry::Point3::new(pos[0], pos[1], pos[2]);
    if !pos.is_finite() {
        return Err(CommandError::Invalid(format!("{label}: origin must be finite")));
    }
    Ok(Location { pos, rot })
}

fn box_point(aabb: Option<crate::geometry::Aabb>, point: BoxPoint, empty: &str) -> Result<[f64; 3], CommandError> {
    let b = aabb.ok_or_else(|| CommandError::Invalid(empty.to_string()))?;
    Ok(match point {
        BoxPoint::Corner => [b.min.x, b.min.y, b.min.z],
        BoxPoint::Centre => [
            (b.min.x + b.max.x) / 2.0,
            (b.min.y + b.max.y) / 2.0,
            (b.min.z + b.max.z) / 2.0,
        ],
    })
}

impl Command for SetWcsOrigin {
    fn apply(&self, world: &World) {
        // Pure world write from stored fields: idempotent under redo.
        let entity = match model::find_by_name(world, &self.entity_name) {
            Some(entity) => entity,
            None => model::spawn(world, &self.entity_name),
        };
        let view = entity.entity_view(world);
        view.add(Wcs); // tags add, not set (zero-sized)
        view.set(self.location);
        for (setup, _, moved) in &self.pivots {
            write_pivot(world, setup, Some(*moved));
        }
    }

    fn invert(&self, world: &World) {
        for (setup, figure, _) in &self.pivots {
            write_pivot(world, setup, Some(*figure));
        }
        let Some(entity) = model::find_by_name(world, &self.entity_name) else {
            return; // already undone (idempotent undo path)
        };
        match self.prev {
            Some(Some(location)) => {
                entity.entity_view(world).set(location);
            }
            Some(None) => {
                entity.entity_view(world).remove(world.component::<Location>());
            }
            None => model::remove(world, &entity), // we created it
        }
    }
}
