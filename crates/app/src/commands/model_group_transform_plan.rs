//! Validated persistent-group transform input snapshots (#4987).
//!
//! Provenance: CamCraft's own group model and ordinary rigid-body
//! bounds/pose algebra; no vendor implementation was consulted.

use std::collections::HashSet;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use super::fixture::check_location;
use super::CommandError;
use crate::geometry::{Point3, Triangle};
use crate::model;
use crate::model_group;
use crate::schema::Location;
use crate::setup_align;

pub(super) const AXES: [[f64; 3]; 3] =
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[derive(Clone, Debug)]
pub(super) struct GroupMember {
    pub(super) name: String,
    entity: Entity,
    facets: Arc<[Triangle]>,
    pub(super) document: Location,
    pub(super) shown: Location,
}

/// The exact member geometry, poses and combined centre at one group
/// transform planning point. A UI drag keeps this immutable snapshot so
/// a changed membership, pose or mesh is refused instead of committing a
/// transform that differs from its preview.
#[derive(Clone, Debug)]
pub struct ModelGroupTransformPlan {
    pub(super) key: String,
    label: String,
    setup: Option<String>,
    pub(super) alignment: Option<Location>,
    members: Vec<String>,
    pub(super) member_inputs: Vec<GroupMember>,
    pivot: Point3,
}

impl PartialEq for ModelGroupTransformPlan {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.label == other.label
            && self.setup == other.setup
            && self.alignment == other.alignment
            && self.members == other.members
            && self.pivot == other.pivot
            && self.member_inputs.len() == other.member_inputs.len()
            && self
                .member_inputs
                .iter()
                .zip(&other.member_inputs)
                .all(|(left, right)| {
                    left.name == right.name
                        && left.entity == right.entity
                        && Arc::ptr_eq(&left.facets, &right.facets)
                        && left.document == right.document
                        && left.shown == right.shown
                })
    }
}

impl ModelGroupTransformPlan {
    /// Read and validate every member and the strict combined bounds centre
    /// in one declared setup, or the active setup when `setup` is absent.
    pub fn new(world: &World, key: &str, setup: Option<&str>) -> Result<Self, CommandError> {
        let setup = resolve_setup(world, setup)?;
        let entity =
            model::find_by_name(world, key).ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let definition = model_group::definition_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))?;
        if definition.members.is_empty() {
            return Err(CommandError::Invalid(format!(
                "model group '{key}' has no members"
            )));
        }
        let alignment = setup_align::alignment(world, setup.as_deref());
        let mut seen = HashSet::new();
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut member_inputs = Vec::with_capacity(definition.members.len());
        for name in &definition.members {
            if !seen.insert(name.clone()) {
                return Err(CommandError::Invalid(format!(
                    "model group '{key}' names member '{name}' twice"
                )));
            }
            let member = model::find_by_name(world, name)
                .ok_or_else(|| invalid_member(key, name, "does not exist"))?;
            if !model_group::groupable_model(world, name) {
                return Err(invalid_member(
                    key,
                    name,
                    "is not an ordinary part model",
                ));
            }
            let facets = model::facets_of(world, &member)
                .ok_or_else(|| invalid_member(key, name, "has no usable geometry"))?;
            if facets.is_empty() {
                return Err(invalid_member(key, name, "has no usable geometry"));
            }
            let document = model::transform_of(world, &member).unwrap_or_default();
            let _ = check_location(document, &format!("model group '{key}' member '{name}'"))?;
            let shown = setup_align::pose_in(world, &member, setup.as_deref())
                .ok_or_else(|| invalid_member(key, name, "has no placement"))?;
            let _ = check_location(shown, &format!("model group '{key}' member '{name}' shown"))?;
            for point in facets
                .iter()
                .flat_map(|triangle| [triangle.a, triangle.b, triangle.c])
                .map(|point| crate::geometry::transform_point(point, shown.pos, shown.rot))
            {
                let values = [point.x, point.y, point.z];
                if !values.iter().all(|value| value.is_finite()) {
                    return Err(invalid_member(
                        key,
                        name,
                        "has geometry that leaves finite space",
                    ));
                }
                for (axis, value) in values.into_iter().enumerate() {
                    lo[axis] = lo[axis].min(value);
                    hi[axis] = hi[axis].max(value);
                }
            }
            member_inputs.push(GroupMember {
                name: name.clone(),
                entity: member,
                facets,
                document,
                shown,
            });
        }
        let pivot = Point3::new(
            lo[0] * 0.5 + hi[0] * 0.5,
            lo[1] * 0.5 + hi[1] * 0.5,
            lo[2] * 0.5 + hi[2] * 0.5,
        );
        if !pivot.is_finite() {
            return Err(CommandError::Invalid(format!(
                "model group '{key}' has no finite bounds centre"
            )));
        }
        Ok(Self {
            key: key.to_owned(),
            label: definition.label,
            setup,
            alignment,
            members: definition.members,
            member_inputs,
            pivot,
        })
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn setup(&self) -> Option<&str> {
        self.setup.as_deref()
    }

    #[must_use]
    pub fn members(&self) -> &[String] {
        &self.members
    }

    #[must_use]
    pub fn pivot(&self) -> Point3 {
        self.pivot
    }

    pub(super) fn ensure_current(&self, current: &Self) -> Result<(), CommandError> {
        if self.key != current.key
            || self.setup != current.setup
            || self.members != current.members
        {
            return Err(CommandError::Invalid(format!(
                "model group '{}' changed membership or setup after the drag began",
                self.key
            )));
        }
        for (before, after) in self.member_inputs.iter().zip(&current.member_inputs) {
            if before.entity != after.entity
                || !Arc::ptr_eq(&before.facets, &after.facets)
                || !same_location(before.document, after.document)
                || !same_location(before.shown, after.shown)
            {
                return Err(CommandError::Invalid(format!(
                    "model group '{}' member '{}' changed after the drag began",
                    self.key, before.name
                )));
            }
        }
        Ok(())
    }
}

fn resolve_setup(world: &World, setup: Option<&str>) -> Result<Option<String>, CommandError> {
    match setup {
        Some(name) if !crate::setup::exists(world, name) => Err(CommandError::Invalid(format!(
            "no setup named '{name}'"
        ))),
        Some(name) => Ok(Some(name.to_owned())),
        None => Ok(crate::setup::active(world)),
    }
}

fn invalid_member(key: &str, member: &str, why: &str) -> CommandError {
    CommandError::Invalid(format!(
        "model group '{key}' member '{member}' {why}"
    ))
}

fn same_location(a: Location, b: Location) -> bool {
    let a = [a.pos.x, a.pos.y, a.pos.z, a.rot[0], a.rot[1], a.rot[2], a.rot[3]];
    let b = [b.pos.x, b.pos.y, b.pos.z, b.rot[0], b.rot[1], b.rot[2], b.rot[3]];
    a.into_iter()
        .zip(b)
        .all(|(left, right)| left.to_bits() == right.to_bits())
}

pub(super) fn checked_axis(axis: usize) -> Result<[f64; 3], CommandError> {
    AXES.get(axis)
        .copied()
        .ok_or_else(|| CommandError::Invalid(format!("axis {axis} is not X, Y or Z")))
}

pub(super) fn checked_value(value: f64, kind: &str) -> Result<(), CommandError> {
    if !value.is_finite() {
        return Err(CommandError::Invalid(format!(
            "model group {kind} must be finite"
        )));
    }
    if value == 0.0 {
        return Err(CommandError::Invalid(format!(
            "model group {kind} is zero"
        )));
    }
    Ok(())
}

pub(super) fn current_plan(
    world: &World,
    key: &str,
    setup: Option<&str>,
    expected: Option<&ModelGroupTransformPlan>,
) -> Result<ModelGroupTransformPlan, CommandError> {
    let current = ModelGroupTransformPlan::new(world, key, setup)?;
    if let Some(expected) = expected {
        expected.ensure_current(&current)?;
    }
    Ok(current)
}
