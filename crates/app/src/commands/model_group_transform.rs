//! Atomic persistent-model-group Move and Rotate commands (#4987).
//!
//! Provenance: CamCraft's own group model and standard rigid transforms;
//! no vendor implementation or material was consulted.

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::fixture::check_location;
use super::model_group_transform_plan::{
    checked_axis, checked_value, current_plan, GroupMember,
};
use super::move_model::MoveModel;
use super::{BatchCommand, Command, CommandError};
use crate::geometry::{Point3, quat_from_axis_angle, quat_rotate_point};
use crate::schema::Location;
use crate::setup_align;

pub use super::model_group_transform_plan::ModelGroupTransformPlan;

#[derive(Clone, Copy, Debug, PartialEq)]
struct MemberPose {
    name_index: usize,
    before: Location,
    after: Location,
}

#[derive(Clone, Debug)]
struct StockPose {
    name: String,
    before: Location,
    after: Location,
}

struct GroupTransform {
    plan: ModelGroupTransformPlan,
    batch: BatchCommand,
    member_poses: Vec<MemberPose>,
    following_stock: Vec<StockPose>,
    warnings: Vec<String>,
}

impl GroupTransform {
    fn build(
        world: &World,
        plan: ModelGroupTransformPlan,
        label: String,
        solve: impl Fn(&GroupMember, &ModelGroupTransformPlan) -> Result<Location, CommandError>,
    ) -> Result<Self, CommandError> {
        let mut commands: Vec<Box<dyn Command>> = Vec::with_capacity(plan.member_inputs.len());
        let mut member_poses = Vec::with_capacity(plan.member_inputs.len());
        let mut following_stock = Vec::new();
        let mut warnings = Vec::new();
        let mut stock_owner = HashSet::new();
        for (name_index, member) in plan.member_inputs.iter().enumerate() {
            let next = solve(member, &plan)?;
            let command = MoveModel::new(world, &member.name, next)?;
            for (stock, before, after) in command.following_stock_poses() {
                if !stock_owner.insert(stock.to_owned()) {
                    return Err(CommandError::Invalid(format!(
                        "model group '{}' would move stock '{stock}' more than once",
                        plan.key
                    )));
                }
                following_stock.push(StockPose {
                    name: stock.to_owned(),
                    before,
                    after,
                });
            }
            if let Some(warning) = command.warning()
                && !warnings.iter().any(|old| old == warning)
            {
                warnings.push(warning.to_owned());
            }
            member_poses.push(MemberPose {
                name_index,
                before: command.before(),
                after: command.after(),
            });
            commands.push(Box::new(command));
        }
        let batch = BatchCommand::new(label, commands);
        Ok(Self {
            plan,
            batch,
            member_poses,
            following_stock,
            warnings,
        })
    }

    fn member_poses(&self) -> impl Iterator<Item = (&str, Location, Location)> {
        self.member_poses.iter().map(|pose| {
            (
                self.plan.member_inputs[pose.name_index].name.as_str(),
                pose.before,
                pose.after,
            )
        })
    }

    fn following_stock_poses(
        &self,
    ) -> impl Iterator<Item = (&str, Location, Location)> {
        self.following_stock
            .iter()
            .map(|stock| (stock.name.as_str(), stock.before, stock.after))
    }
}

/// Move every member by one axis distance in the selected setup frame.
pub struct MoveModelGroup {
    inner: GroupTransform,
    axis: usize,
    distance: f64,
}

impl MoveModelGroup {
    pub fn new(
        world: &World,
        key: &str,
        setup: Option<&str>,
        axis: usize,
        distance: f64,
    ) -> Result<Self, CommandError> {
        Self::build(world, key, setup, axis, distance, None)
    }

    /// Build the release command from a held drag's exact plan.
    pub fn from_plan(
        world: &World,
        expected: &ModelGroupTransformPlan,
        axis: usize,
        distance: f64,
    ) -> Result<Self, CommandError> {
        check_drag_setup(world, expected)?;
        Self::build(
            world,
            expected.key(),
            expected.setup(),
            axis,
            distance,
            Some(expected),
        )
    }

    fn build(
        world: &World,
        key: &str,
        setup: Option<&str>,
        axis: usize,
        distance: f64,
        expected: Option<&ModelGroupTransformPlan>,
    ) -> Result<Self, CommandError> {
        checked_value(distance, "move distance")?;
        let direction = checked_axis(axis)?;
        let plan = current_plan(world, key, setup, expected)?;
        let label = format!("moved model group '{}' ({key})", plan.label());
        let inner = GroupTransform::build(world, plan, label, |member, plan| {
            let shown_delta = Point3::new(
                direction[0] * distance,
                direction[1] * distance,
                direction[2] * distance,
            );
            let document_delta = match plan.alignment {
                Some(alignment) => quat_rotate_point(
                    crate::geometry::quat_conjugate(alignment.rot),
                    shown_delta,
                ),
                None => shown_delta,
            };
            let next = Location {
                pos: Point3::new(
                    member.document.pos.x + document_delta.x,
                    member.document.pos.y + document_delta.y,
                    member.document.pos.z + document_delta.z,
                ),
                rot: member.document.rot,
            };
            check_location(next, &format!("model group '{key}' member '{}'", member.name))
        })?;
        Ok(Self {
            inner,
            axis,
            distance,
        })
    }

    #[must_use]
    pub fn plan(&self) -> &ModelGroupTransformPlan {
        &self.inner.plan
    }

    #[must_use]
    pub fn axis(&self) -> usize {
        self.axis
    }

    #[must_use]
    pub fn distance(&self) -> f64 {
        self.distance
    }

    pub fn member_poses(&self) -> impl Iterator<Item = (&str, Location, Location)> {
        self.inner.member_poses()
    }

    pub fn following_stock(&self) -> impl Iterator<Item = &str> {
        self.inner
            .following_stock
            .iter()
            .map(|stock| stock.name.as_str())
    }

    pub fn following_stock_poses(
        &self,
    ) -> impl Iterator<Item = (&str, Location, Location)> {
        self.inner.following_stock_poses()
    }

    pub fn warnings(&self) -> impl Iterator<Item = &str> {
        self.inner.warnings.iter().map(String::as_str)
    }
}

impl Command for MoveModelGroup {
    fn apply(&self, world: &World) {
        self.inner.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.inner.batch.invert(world);
    }
}

/// Rotate every member about the combined group bounds centre in one setup
/// frame, preserving the exact relative member poses.
pub struct RotateModelGroup {
    inner: GroupTransform,
    axis: usize,
    angle_rad: f64,
}

impl RotateModelGroup {
    pub fn new(
        world: &World,
        key: &str,
        setup: Option<&str>,
        axis: usize,
        angle_rad: f64,
    ) -> Result<Self, CommandError> {
        Self::build(world, key, setup, axis, angle_rad, None)
    }

    /// Build the release command from a held drag's exact plan.
    pub fn from_plan(
        world: &World,
        expected: &ModelGroupTransformPlan,
        axis: usize,
        angle_rad: f64,
    ) -> Result<Self, CommandError> {
        check_drag_setup(world, expected)?;
        Self::build(
            world,
            expected.key(),
            expected.setup(),
            axis,
            angle_rad,
            Some(expected),
        )
    }

    fn build(
        world: &World,
        key: &str,
        setup: Option<&str>,
        axis: usize,
        angle_rad: f64,
        expected: Option<&ModelGroupTransformPlan>,
    ) -> Result<Self, CommandError> {
        checked_value(angle_rad, "rotation angle")?;
        checked_axis(axis)?;
        let plan = current_plan(world, key, setup, expected)?;
        let rotation = quat_from_axis_angle(axis, angle_rad);
        let center = plan.pivot();
        let rc = quat_rotate_point(rotation, center);
        let turn = Location {
            pos: Point3::new(center.x - rc.x, center.y - rc.y, center.z - rc.z),
            rot: rotation,
        };
        let label = format!("rotated model group '{}' ({key})", plan.label());
        let inner = GroupTransform::build(world, plan, label, |member, plan| {
            let shown = setup_align::compose(turn, member.shown);
            let document = match plan.alignment {
                Some(alignment) => setup_align::compose(setup_align::inverse(alignment), shown),
                None => shown,
            };
            check_location(
                document,
                &format!("model group '{key}' member '{}'", member.name),
            )
        })?;
        Ok(Self {
            inner,
            axis,
            angle_rad,
        })
    }

    #[must_use]
    pub fn plan(&self) -> &ModelGroupTransformPlan {
        &self.inner.plan
    }

    #[must_use]
    pub fn axis(&self) -> usize {
        self.axis
    }

    #[must_use]
    pub fn angle_rad(&self) -> f64 {
        self.angle_rad
    }

    pub fn member_poses(&self) -> impl Iterator<Item = (&str, Location, Location)> {
        self.inner.member_poses()
    }

    pub fn following_stock(&self) -> impl Iterator<Item = &str> {
        self.inner
            .following_stock
            .iter()
            .map(|stock| stock.name.as_str())
    }

    pub fn following_stock_poses(
        &self,
    ) -> impl Iterator<Item = (&str, Location, Location)> {
        self.inner.following_stock_poses()
    }

    pub fn warnings(&self) -> impl Iterator<Item = &str> {
        self.inner.warnings.iter().map(String::as_str)
    }
}

impl Command for RotateModelGroup {
    fn apply(&self, world: &World) {
        self.inner.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.inner.batch.invert(world);
    }
}

fn check_drag_setup(world: &World, expected: &ModelGroupTransformPlan) -> Result<(), CommandError> {
    if crate::setup::active(world).as_deref() != expected.setup() {
        return Err(CommandError::Invalid(format!(
            "the active setup changed after model group '{}' drag began",
            expected.key()
        )));
    }
    Ok(())
}
