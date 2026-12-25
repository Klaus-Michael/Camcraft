//! Drill chuck identification for setup and side-load review, from the document's holder or component stack.

use camcraft_tools::component::{ADAPTIVE_PORT, ComponentKind};
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::holder_library::{Clamp, HolderEntry, HolderRef};
use flecs_ecs::prelude::{Entity, World};

use crate::posting::GateWarning;
use crate::tools::ToolKind;
use crate::{model, tool_assembly};

pub const SIDE_LOAD: &str = "a drill chuck does not hold side load";

pub(super) fn entry(reference: &HolderRef) -> Option<HolderEntry> {
    reference
        .resolve()
        .ok()
        .filter(|e| matches!(e.clamp, Clamp::DrillChuck { .. }))
}

/// Identify the jaws by their connection, even after a copy, rename or outline edit.
pub(crate) fn holder(world: &World, tool: &Entity) -> Option<String> {
    let body = super::body_of(world, tool)?;
    if let Some(reference) = body.library {
        entry(&reference)?;
        return Some(format!(
            "{}  GAUGE {} mm  STICK-OUT {} mm",
            reference.entry, reference.gauge_len, reference.projection
        ));
    }
    if body.source != tool_assembly::ASSEMBLY_SOURCE {
        return None;
    }
    let stack = tool_assembly::assembly_of(world, tool)?;
    let table = tool_assembly::components(world);
    stack.0.iter().find_map(|link| {
        let row = table.iter().find(|r| r.component.id() == link.component)?;
        let ComponentKind::AdaptiveItem {
            csw:
                ConnectionCode::DrillChuck {
                    min_shank,
                    max_shank,
                },
            mcs,
        } = row.component.kind()
        else {
            return None;
        };
        let name = row.component.name();
        let gauge = row
            .geometry
            .port(ADAPTIVE_PORT)
            .map_or_else(String::new, |p| format!("  GAUGE {} mm", -p.origin()[2]));
        Some(format!(
            "{name}  {mcs} keyless drill chuck {min_shank}-{max_shank} mm{gauge}"
        ))
    })
}

#[must_use]
pub fn axial(kind: ToolKind) -> bool {
    matches!(
        kind,
        ToolKind::Drill
            | ToolKind::SpotDrill
            | ToolKind::CenterDrill
            | ToolKind::Reamer
            | ToolKind::Tap
            | ToolKind::Counterbore
    )
}

#[must_use]
pub fn side_load(world: &World, entity: &Entity) -> bool {
    let Some(op) = model::operation_of(world, entity).filter(|o| !o.suppressed) else {
        return false;
    };
    let Some(tool) = model::find_by_name(world, &op.tool) else {
        return false;
    };
    model::tool_of(world, &tool).is_some_and(|t| !axial(t.kind)) && holder(world, &tool).is_some()
}

pub(crate) fn warnings(world: &World) -> Vec<GateWarning> {
    crate::active_program::membership(world)
        .active
        .iter()
        .filter(|(_, e)| side_load(world, e))
        .map(|(op, _)| GateWarning {
            op: op.clone(),
            kind: "drill_chuck",
            message: SIDE_LOAD.to_owned(),
        })
        .collect()
}

#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    warnings(world)
        .into_iter()
        .filter(|w| ops.is_none_or(|o| o.contains(&w.op)))
        .map(|w| format!("{}: {}", w.op, w.message))
        .collect()
}
