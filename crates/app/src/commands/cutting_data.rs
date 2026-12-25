//! Cutting-data commands (M13.2): `SetWorkMaterial` states the
//! document's workpiece material (and, #890, seeds the tools' rows for
//! it); `ApplyCuttingData` lands an
//! operation's feeds-and-speeds suggestion as ONE undo unit - the
//! feed through `EditOperationParams`, the spindle speed through
//! `ChangeTool` (the tool's rpm IS the program's spindle word; #7569:
//! built with `judged`, no hold - the suggestion reads the operation's
//! setup machine, so one machine judges the pair). A
//! turning op (#891) also takes its plunge feed, and its tool the
//! surface speed and feed per rev the suggestion read. An operation
//! with its own spindle speed (#5172) takes the suggested rpm as that
//! override and leaves the shared tool untouched.
//!
//! Provenance: our own commands, the theme's snapshot-and-restore law
//! for the singleton and a composite of our own two edit commands for
//! the suggestion; specced from ROADMAP M13.2. Never silent: the
//! suggestion is computed and validated at construction, and a
//! suggestion equal to what the op already runs is refused (no no-ops
//! in the history), so a click is the only way numbers move.

use flecs_ecs::prelude::World;

use crate::commands::{ChangeTool, Command, CommandError, EditOperationParams};
use crate::cutting::{self, Suggestion};
use crate::cutting_rows;
use crate::model;
use crate::tools::{TurningData, WorkMaterial};

/// State the document's workpiece material - and (#890) seed it: every
/// tool runs its row in force for the new material (the row naming it,
/// else, #2015, its `Unknown` row) (`ChangeTool`), and every operation
/// takes its tool's seeds for the material in force on its setup -
/// the feed of a row naming it, the row's stepdown / stepover
/// (`EditOperationParams`), all in this one undo step. Numbers no row
/// speaks for stay as they are.
pub struct SetWorkMaterial {
    prev: Option<WorkMaterial>,
    next: Option<WorkMaterial>,
    tools: Vec<ChangeTool>,
    ops: Vec<EditOperationParams>,
}

impl SetWorkMaterial {
    pub fn new(world: &World, next: Option<WorkMaterial>) -> Result<Self, CommandError> {
        let prev = cutting::material_of(world);
        if prev == next {
            return Err(CommandError::Invalid("that workpiece material is already stated".to_owned()));
        }
        let mut tools = Vec::new();
        let mut ops = Vec::new();
        let named = model::named_entities(world);
        for (name, e) in &named {
            if let Some(t) = model::tool_of(world, e)
                && let Some(seeded) = cutting_rows::seeded_for(&t, next)
            {
                tools.push(ChangeTool::seeding(world, name, seeded)?);
            }
        }
        for (name, e) in &named {
            let Some(op) = model::operation_of(world, e) else { continue };
            let Some(tool) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else {
                continue;
            };
            // #2015: a setup whose stock states its own material keeps
            // that material's row; the rest take the new document one.
            let material = crate::stock_material::of_setup(world, op.setup.as_deref()).or(next);
            let prev_in_force = crate::stock_material::in_force(world, op.setup.as_deref());
            if let Some(params) = cutting_rows::reseeded_params(&op.params, &tool, prev_in_force, material, next) {
                ops.push(EditOperationParams::new(world, name, params)?);
            }
        }
        Ok(Self { prev, next, tools, ops })
    }

    /// How many tools and operations the material's rows re-seeded.
    #[must_use]
    pub fn seeded(&self) -> (usize, usize) {
        (self.tools.len(), self.ops.len())
    }
}

impl Command for SetWorkMaterial {
    fn apply(&self, world: &World) {
        cutting::material_set(world, self.next);
        for t in &self.tools {
            t.apply(world);
        }
        for o in &self.ops {
            o.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for o in self.ops.iter().rev() {
            o.invert(world);
        }
        for t in self.tools.iter().rev() {
            t.invert(world);
        }
        cutting::material_set(world, self.prev);
    }
}

/// The suggestion, applied: either half may be absent when that number
/// already matches, never both.
pub struct ApplyCuttingData {
    edit: Option<EditOperationParams>,
    tool: Option<ChangeTool>,
    suggestion: Suggestion,
}

impl ApplyCuttingData {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let s = cutting::suggest(world, name).map_err(CommandError::Invalid)?;
        let op = model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        let mut params = op.params.clone();
        let mut next = tool.clone();
        let override_rpm = op.spindle_rpm.is_some();
        // #8143: the speed the operation runs is its tool's row for the
        // material in force on its setup; the suggestion lands in that row
        // (the tool's own speed is the `Unknown` row's).
        let rpm_now = op.spindle_rpm.unwrap_or_else(|| cutting_rows::rpm_in(world, op.setup.as_deref(), &tool));
        if !override_rpm {
            // S and F together, in the row that `rpm_in` reads for this setup.
            next = cutting_rows::with_row_speed(&tool, crate::stock_material::in_force(world, op.setup.as_deref()), s.rpm, Some(s.feed));
        }
        let edit_params = if let Some(plan) = s.turning {
            // #891: a turning op takes the feed AND the plunge at the
            // suggested rpm, and the tool keeps the Vc and feed per rev
            // it now runs (its own max-rpm clamp stays as stated).
            let (feed, plunge) = crate::cutting_turn::turn_feeds_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no turning feed to suggest", op.params.kind()))
            })?;
            *feed = s.feed;
            *plunge = plan.plunge_feed;
            // #5172: an operation with its own spindle speed writes
            // nothing to the shared tool - its Vc and feed per rev are
            // the G96 words of every other operation on that tool.
            if !override_rpm {
                next.turning =
                    Some(TurningData { vc: s.vc, feed_per_rev: s.fz, max_rpm: plan.max_rpm });
            }
            (params != op.params).then_some(params)
        } else if s.hole.is_some() {
            // #897: a drill op takes the feed AND the plunge feed its
            // cycles send, at the suggested rpm (the same number).
            let (feed, plunge) = crate::cutting_hole::hole_feeds_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no drill feed to suggest", op.params.kind()))
            })?;
            let moved = *feed != s.feed || *plunge != s.feed;
            (*feed, *plunge) = (s.feed, s.feed);
            moved.then_some(params)
        } else {
            let feed = cutting::feed_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no milling feed to suggest", op.params.kind()))
            })?;
            let moved = *feed != s.feed;
            *feed = s.feed;
            moved.then_some(params)
        };
        let next_override = if override_rpm && (rpm_now - s.rpm).abs() >= 1e-9 {
            Some(Some(s.rpm))
        } else {
            None
        };
        let edit = match (edit_params, next_override) {
            (Some(p), Some(r)) => Some(EditOperationParams::with_params_and_spindle_rpm(world, name, p, r, false)?),
            (Some(p), None) => Some(EditOperationParams::new(world, name, p)?),
            (None, Some(r)) => Some(EditOperationParams::with_spindle_rpm(world, name, r)?),
            (None, None) => None,
        };
        // #7569: `judged`, not `new` - the suggestion reads the operation's
        // setup machine, and a hold here would read the active setup's
        // maximum. One machine judges the pair the suggestion states.
        let change = if next == tool { None } else { Some(ChangeTool::judged(world, &op.tool, next, true)?) };
        if edit.is_none() && change.is_none() {
            let u = crate::units::of(world);
            return Err(CommandError::Invalid(format!(
                "{name} already runs the suggestion ({:.0} rpm, {} {})",
                s.rpm,
                crate::units::feed(s.feed, u),
                u.feed_suffix()
            )));
        }
        Ok(Self { edit, tool: change, suggestion: s })
    }

    /// What was applied, for the status line.
    #[must_use]
    pub fn suggestion(&self) -> &Suggestion {
        &self.suggestion
    }
}

impl Command for ApplyCuttingData {
    fn apply(&self, world: &World) {
        if let Some(e) = &self.edit {
            e.apply(world);
        }
        if let Some(t) = &self.tool {
            t.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(t) = &self.tool {
            t.invert(world);
        }
        if let Some(e) = &self.edit {
            e.invert(world);
        }
    }
}
