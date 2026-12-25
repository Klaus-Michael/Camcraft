//! Planning and apply helpers of an import (#7045: split out of `mod.rs` to
//! keep it under 400 lines). Our own command model.

use flecs_ecs::prelude::World;

use super::report::ImportReport;
use crate::commands::{CommandError, DeleteTool};
use crate::model;
use crate::schema::{ToolBody, ToolDef};
use crate::spun::SpunProfile;
use crate::tool_body;
use crate::tool_cutter;
use crate::tools::Tool;

pub(super) fn change_refusal(
    world: &World,
    name: &str,
    prev: &Tool,
    next: &Tool,
    landing: Option<&ToolBody>,
    landing_cutter: Option<&SpunProfile>,
) -> Option<String> {
    if let Some(why) = next.torch_refusal() {
        return Some(format!("tool '{name}': {why}"));
    }
    if let Some(msg) = crate::operation::tool_gate::retype_refusal(world, name, prev.kind, next.kind) {
        return Some(msg);
    }
    let entity = model::find_by_name(world, name)?;
    if let Some(body) = landing.cloned().or_else(|| tool_body::body_of(world, &entity))
        && let Err(e) = tool_body::fits(next, &body)
    {
        return Some(format!("tool '{name}': {e}"));
    }
    if let Some(c) = landing_cutter.cloned().or_else(|| tool_cutter::cutter_of(world, &entity))
        && let Err(e) = camcraft_tools::cutter_profile::agrees(next, &c)
    {
        return Some(format!("tool '{name}': the drawn cutter profile no longer fits: {e}"));
    }
    None
}

pub(super) fn collect_replace_removals(
    world: &World,
    names: &[String],
) -> Result<(Vec<String>, Vec<DeleteTool>), CommandError> {
    let mut removed = Vec::new();
    let mut dels = Vec::new();
    for (name, entity) in model::named_entities(world) {
        if model::tool_of(world, &entity).is_none() || names.contains(&name) {
            continue;
        }
        let users: Vec<String> = model::named_entities(world)
            .into_iter()
            .filter(|(_, e)| model::operation_of(world, e).is_some_and(|op| op.tool == name))
            .map(|(n, _)| n)
            .collect();
        if let Some(first) = users.first() {
            let more = users.len().saturating_sub(1);
            let more = if more == 0 { String::new() } else { format!(" (and {more} more)") };
            return Err(CommandError::Invalid(format!(
                "replace would remove tool '{name}', but operation {first}{more} uses it - keep it in the library or give the operation another tool; nothing imported"
            )));
        }
        dels.push(DeleteTool::new(world, &name)?);
        removed.push(name);
    }
    Ok((removed, dels))
}

pub(super) fn report_has(report: &ImportReport, name: &str) -> bool {
    [&report.skipped, &report.updated, &report.replaced]
        .iter()
        .any(|v| v.iter().any(|n| n == name))
        || report.renamed.iter().any(|(from, _)| from == name)
}

pub(super) fn put(world: &World, name: &str, tool: &Tool, number: Option<u32>) {
    if let Some(entity) = model::find_by_name(world, name) {
        let number = number.or_else(|| model::tool_number_of(world, &entity));
        entity.entity_view(world).set(ToolDef { tool: tool.clone(), number });
    }
}

pub(super) fn put_body(world: &World, name: &str, body: Option<&ToolBody>) {
    if let Some(entity) = model::find_by_name(world, name) {
        tool_body::set_body(world, &entity, body);
    }
}

pub(super) fn put_cutter(world: &World, name: &str, cutter: Option<&SpunProfile>) {
    if let Some(entity) = model::find_by_name(world, name) {
        tool_cutter::set_cutter(world, &entity, cutter);
    }
}
