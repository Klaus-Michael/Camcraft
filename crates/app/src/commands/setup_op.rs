//! Move an operation between setups (split from `commands/setup.rs`).

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{Operation, OperationMeta};
use crate::setup;

/// Move an operation into another setup (or into the implicit first
/// position with `None`). The stamp is KEPT: resolved heights and the
/// stock's identity re-digest on the next question, so the operation
/// reads Ok when the placements match and Stale when they do not - the
/// staleness law answering, not this command assuming.
pub struct SetOperationSetup {
    name: String,
    prev: Operation,
    next: Operation,
    prev_meta: OperationMeta,
    next_meta: OperationMeta,
    /// Target siblings whose positions the append pins (key, before, after).
    pinned: Vec<(String, OperationMeta, OperationMeta)>,
}

impl SetOperationSetup {
    pub fn new(
        world: &World,
        op_name: &str,
        target: Option<&str>,
    ) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, op_name)
            .ok_or_else(|| CommandError::NotFound(op_name.to_string()))?;
        let prev = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{op_name}' is not an operation")))?;
        if let Some(why) = prev.params.face_floor_stock_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        if let Some(t) = target
            && !setup::exists(world, t)
        {
            return Err(CommandError::NotFound(t.to_string()));
        }
        if target == prev.setup.as_deref() {
            return Err(CommandError::Invalid(format!(
                "'{op_name}' already machines in {}",
                target.map_or_else(|| "the first setup".to_string(), str::to_string)
            )));
        }
        // #3406: a part-in-spindle setup takes no milling operation.
        crate::part_in_spindle::door(world, target, &prev.params).transpose().map_err(CommandError::Invalid)?;
        // #1862: a DXF profile belongs to one setup - an operation on it
        // does not move to a different one, and a 3D kind does not move
        // into a setup whose model is virtual.
        crate::commands::operation::sketch_gate(world, target, &prev.src, &prev.params)?;
        let mut next = Operation {
            setup: target.map(str::to_string),
            ..prev.clone()
        };
        let prev_meta = model::operation_meta_of(world, &entity);
        if prev_meta.setup_work_offset_probe
            && setup::effective(world, prev.setup.as_deref()) != setup::effective(world, target)
        {
            return Err(CommandError::Invalid(format!(
                "'{op_name}' is the setup's work-offset probe operation - disable 'Probe work offset' instead of moving it"
            )));
        }
        let mut next_meta = prev_meta.clone();
        crate::commands::turn_places::Places::copy(world, &prev).place(world, op_name, &mut next, &mut next_meta.needs_review)?;
        // #3022: the program order is the user's. A move that keeps the
        // effective setup (implicit `None` <-> the first setup) keeps its
        // position. A real move lands LAST in the target, as a new op
        // does, so ops moved one by one keep their relative order. The
        // old `None` rank fell into the name-ordered tail (tap before
        // its tap drill).
        let mut pinned = Vec::new();
        if setup::effective(world, prev.setup.as_deref()) != setup::effective(world, target) {
            let (siblings, order) = crate::commands::operation::append_position(world, target)?;
            pinned = siblings.into_iter().filter(|(key, _, _)| key != op_name).collect();
            next_meta.order = Some(order);
        }
        Ok(SetOperationSetup {
            name: op_name.to_string(),
            prev,
            next,
            prev_meta,
            next_meta,
            pinned,
        })
    }
}

fn set_pinned(world: &World, rows: &[(String, OperationMeta, OperationMeta)], after: bool) {
    for (key, before, next) in rows {
        if let Some(entity) = model::find_by_name(world, key) {
            entity.entity_view(world).set(if after { next.clone() } else { before.clone() });
        }
    }
}

impl Command for SetOperationSetup {
    fn apply(&self, world: &World) {
        set_pinned(world, &self.pinned, true);
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
            entity.entity_view(world).set(self.next_meta.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
            entity.entity_view(world).set(self.prev_meta.clone());
        }
        set_pinned(world, &self.pinned, false);
    }
}
