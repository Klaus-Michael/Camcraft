//! View target and cache for one-part or persistent-group transforms (#4987).
//!
//! Provenance: CamCraft's own Browser target law and the app's group
//! transform planner. Cached inputs are the entity geometry and shown pose.

use std::sync::Arc;

use camcraft_app::commands::{CommandError, ModelGroupTransformPlan};
use camcraft_app::geometry::{Point3, Triangle, transform_point};
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::schema::Location;
use flecs_ecs::prelude::Entity;

use crate::state::{State, UiTarget};

#[derive(Clone, Debug)]
pub(crate) enum TransformTarget {
    Model { name: String, center: [f64; 3] },
    Group { plan: ModelGroupTransformPlan, center: [f64; 3] },
}

impl TransformTarget {
    #[must_use]
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Model { name, .. } => name,
            Self::Group { plan, .. } => plan.key(),
        }
    }

    #[must_use]
    pub(crate) fn center(&self) -> [f64; 3] {
        match self {
            Self::Model { center, .. } | Self::Group { center, .. } => *center,
        }
    }

    #[must_use]
    pub(crate) fn group_plan(&self) -> Option<&ModelGroupTransformPlan> {
        match self {
            Self::Model { .. } => None,
            Self::Group { plan, .. } => Some(plan),
        }
    }

    #[must_use]
    fn has_visible_member(&self, state: &State) -> bool {
        match self {
            Self::Model { .. } => true,
            Self::Group { plan, .. } => plan
                .members()
                .iter()
                .any(|member| !state.hidden_in_view(member)),
        }
    }
}

/// One selected, shown ordinary part. This is the unchanged single-model
/// target; a selected group is intentionally not accepted as one part.
#[must_use]
pub(crate) fn one_part(state: &State) -> Option<(String, Entity)> {
    if state.play_elsewhere || matches!(state.pane_target(), UiTarget::ModelGroup(_)) {
        return None;
    }
    let mut picked = model::model_entities(&state.world).into_iter().filter(|(name, entity)| {
        camcraft_app::setup_align::is_part(&state.world, entity)
            && state.selection.is_selected(&state.world, entity)
            && !state.hidden_in_view(name)
    });
    let one = picked.next()?;
    picked.next().is_none().then_some(one)
}

/// Resolve the Move/Rotate target. A group remains a target when all its
/// members are hidden; only gizmo grabbing requires a visible member.
pub(crate) fn resolve(state: &State) -> Result<Option<TransformTarget>, CommandError> {
    // #8304: the view shows another setup than the active one, so nothing moves.
    if state.play_elsewhere {
        return Ok(None);
    }
    if let UiTarget::ModelGroup(key) = state.pane_target() {
        let plan = group_center(state, &key)?;
        return Ok(Some(TransformTarget::Group {
            center: point_array(plan.pivot()),
            plan,
        }));
    }
    let Some((name, entity)) = one_part(state) else {
        return Ok(None);
    };
    Ok(shown_center(state, &entity).map(|center| TransformTarget::Model { name, center }))
}

/// A target that a viewport gizmo can grab. All-hidden groups remain valid
/// for typed controls but deliberately expose no hidden-body handle.
#[must_use]
pub(crate) fn grabbable(state: &State) -> Option<TransformTarget> {
    if let UiTarget::ModelGroup(key) = state.pane_target()
        && model_group::group_members(&state.world, &key)
            .is_some_and(|members| members.iter().all(|member| state.hidden_in_view(member)))
    {
        return None;
    }
    resolve(state)
        .ok()
        .flatten()
        .filter(|target| target.has_visible_member(state))
}

fn point_array(point: Point3) -> [f64; 3] {
    [point.x, point.y, point.z]
}

#[derive(Clone)]
struct MemberKey {
    name: String,
    entity: Entity,
    facets: Arc<[Triangle]>,
    pose: [u64; 7],
}

#[derive(Clone)]
struct GroupKey {
    key: String,
    setup: Option<String>,
    members: Vec<MemberKey>,
}

#[derive(Clone)]
enum CenterKey {
    Model(Entity, Arc<[Triangle]>, [u64; 7]),
    Group(GroupKey),
}

impl CenterKey {
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Model(a_entity, a_facets, a_pose), Self::Model(b_entity, b_facets, b_pose)) => {
                a_entity == b_entity && Arc::ptr_eq(a_facets, b_facets) && a_pose == b_pose
            }
            (Self::Group(a), Self::Group(b)) => {
                a.key == b.key
                    && a.setup == b.setup
                    && a.members.len() == b.members.len()
                    && a.members.iter().zip(&b.members).all(|(left, right)| {
                        left.name == right.name
                            && left.entity == right.entity
                            && Arc::ptr_eq(&left.facets, &right.facets)
                            && left.pose == right.pose
                    })
            }
            _ => false,
        }
    }
}

/// Cached bounds centres for the one part or complete group target. The
/// group key contains every member's facet allocation and shown pose.
#[derive(Default)]
pub struct CenterCache {
    key: Option<CenterKey>,
    center: Option<[f64; 3]>,
    plan: Option<ModelGroupTransformPlan>,
    /// How many times the facet vertices were walked.
    pub computes: u64,
}

impl CenterCache {
    pub(crate) fn clear(&mut self) {
        self.key = None;
        self.center = None;
        self.plan = None;
    }
}

fn pose_bits(location: &Location) -> [u64; 7] {
    let [x, y, z, w] = location.rot.map(f64::to_bits);
    [
        location.pos.x.to_bits(),
        location.pos.y.to_bits(),
        location.pos.z.to_bits(),
        x,
        y,
        z,
        w,
    ]
}

fn walk_center(triangles: &[Triangle], location: &Location) -> Option<[f64; 3]> {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for point in triangles
        .iter()
        .flat_map(|triangle| [triangle.a, triangle.b, triangle.c])
    {
        let point = transform_point(point, location.pos, location.rot);
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    }
    let center = [
        low[0] * 0.5 + high[0] * 0.5,
        low[1] * 0.5 + high[1] * 0.5,
        low[2] * 0.5 + high[2] * 0.5,
    ];
    center
        .iter()
        .all(|value| value.is_finite())
        .then_some(center)
}

/// The one model's shown bounds centre, cached between unchanged frames.
#[must_use]
pub(crate) fn shown_center(state: &State, entity: &Entity) -> Option<[f64; 3]> {
    let facets = model::facets_of(&state.world, entity)?;
    let location = camcraft_app::setup_align::view_pose(&state.world, entity)?;
    let key = CenterKey::Model(*entity, facets.clone(), pose_bits(&location));
    let mut cache = state
        .move_center
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if cache.key.as_ref().is_some_and(|old| old.same_as(&key)) {
        return cache.center;
    }
    let center = walk_center(&facets, &location);
    cache.computes = cache.computes.saturating_add(1);
    cache.key = Some(key);
    cache.center = center;
    cache.plan = None;
    center
}

/// The move the drain applies: the shown-frame `delta` brought back into
/// the document frame (an aligned setup shows the part turned), added to
/// the part's stored position; the rotation is kept bit for bit. A
/// non-finite delta makes a non-finite placement, which `MoveModel` refuses
/// by name - the check is not repeated here (#6884).
#[must_use]
pub(crate) fn document_target(state: &State, entity: &Entity, delta: [f64; 3]) -> Location {
    let prev = model::transform_of(&state.world, entity).unwrap_or_default();
    let shown = Point3::new(delta[0], delta[1], delta[2]);
    let d = match camcraft_app::setup_align::alignment(&state.world, camcraft_app::setup::active(&state.world).as_deref()) {
        Some(a) => camcraft_app::geometry::quat_rotate_point(camcraft_app::geometry::quat_conjugate(a.rot), shown),
        None => shown,
    };
    Location { pos: Point3::new(prev.pos.x + d.x, prev.pos.y + d.y, prev.pos.z + d.z), rot: prev.rot }
}

fn group_key(state: &State, key: &str) -> Option<GroupKey> {
    let members = model_group::group_members(&state.world, key)?;
    let setup = camcraft_app::setup::active(&state.world);
    let mut inputs = Vec::with_capacity(members.len());
    for name in members {
        let entity = model::find_by_name(&state.world, &name)?;
        let facets = model::facets_of(&state.world, &entity)?;
        let pose = camcraft_app::setup_align::pose_in(
            &state.world,
            &entity,
            setup.as_deref(),
        )?;
        inputs.push(MemberKey {
            name,
            entity,
            facets,
            pose: pose_bits(&pose),
        });
    }
    Some(GroupKey {
        key: key.to_owned(),
        setup,
        members: inputs,
    })
}

fn group_center(state: &State, key: &str) -> Result<ModelGroupTransformPlan, CommandError> {
    let inputs = group_key(state, key);
    if let Some(inputs) = &inputs {
        let cache_key = CenterKey::Group(inputs.clone());
        let cache = state
            .move_center
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache
            .key
            .as_ref()
            .is_some_and(|old| old.same_as(&cache_key))
            && let Some(plan) = &cache.plan
        {
            return Ok(plan.clone());
        }
    }
    let plan = match ModelGroupTransformPlan::new(
        &state.world,
        key,
        camcraft_app::setup::active(&state.world).as_deref(),
    ) {
        Ok(plan) => plan,
        Err(error) => {
            state
                .move_center
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
            return Err(error);
        }
    };
    if let Some(inputs) = inputs {
        let mut cache = state
            .move_center
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache.computes = cache.computes.saturating_add(1);
        cache.key = Some(CenterKey::Group(inputs));
        cache.center = Some(point_array(plan.pivot()));
        cache.plan = Some(plan.clone());
    }
    Ok(plan)
}

pub(crate) fn clear(state: &State) {
    state
        .move_center
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}
