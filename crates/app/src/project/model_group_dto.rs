//! File mirror and validation for persistent model groups (#4596).
//! Provenance: our own project format and Browser document model.
//!
//! A group is a `model_group` entity with no geometry or CAM payload. A file
//! without groups keeps its old byte shape; an older reader refuses the new
//! kind rather than silently dropping the membership graph.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::schema::ModelGroupDef;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModelGroupDto {
    pub label: String,
    pub order: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
}

fn valid_label(label: &str) -> bool {
    let trimmed = label.trim();
    trimmed == label
        && !label.is_empty()
        && label.chars().count() <= 120
        && !label.chars().any(char::is_control)
}

fn valid_key(key: &str) -> bool {
    let Some(number) = key.strip_prefix("ModelGroup") else {
        return false;
    };
    let Ok(number) = number.parse::<u32>() else {
        return false;
    };
    number != 0 && key == format!("ModelGroup{number}")
}

/// Collect a group payload, `None` on every other entity.
pub(super) fn collect(world: &World, entity: &flecs_ecs::prelude::Entity) -> Option<ModelGroupDto> {
    crate::model_group::definition_of(world, entity).map(|def| ModelGroupDto {
        label: def.label,
        order: def.order,
        members: def.members,
    })
}

fn has_foreign_payload(dto: &EntityDto) -> bool {
    dto.facets.is_some()
        || dto.rev != 0
        || dto.coarse_mm.is_some()
        || dto.file_tolerance
        || dto.fidelity_unknown
        || dto.mesh_open.is_some()
        || dto.solids.is_some()
        || dto.fidelity_vouched.is_some()
        || dto.facet_budget.is_some()
        || dto.step_source.is_some()
        || dto.source.is_some()
        || dto.source_faces.is_some()
        || dto.brep_faces.is_some()
        || dto.modeled_threads.is_some()
        || dto.stock.is_some()
        || dto.copied_stock
        || dto.raw_stock_only
        || dto.raw_stock_print.is_some()
        || dto.stock_material.is_some()
        || dto.tool.is_some()
        || dto.operation.is_some()
        || dto.setup.is_some()
        || dto.fixture.is_some()
        || dto.entry.is_some()
        || dto.pattern.is_some()
        || dto.sketch.is_some()
        || dto.geometry.is_some()
        || dto.flip.is_some()
}

/// Validate the group row's shape before any world write.
pub(super) fn validate(dto: &EntityDto, kind: EntityKind) -> Result<(), ProjectError> {
    let is_group = matches!(kind, EntityKind::ModelGroup);
    if dto.model_group.is_some() != is_group {
        return Err(corrupt(format!(
            "'{}' {}",
            dto.name,
            if is_group {
                "is a model group without its model_group"
            } else {
                "carries a model_group but is not a model group"
            }
        )));
    }
    let Some(group) = &dto.model_group else {
        return Ok(());
    };
    if dto.name.is_empty() {
        return Err(corrupt("a model group must have a stable name"));
    }
    if !valid_key(&dto.name) {
        return Err(corrupt(format!(
            "'{}' is not a canonical ModelGroupN stable key",
            dto.name
        )));
    }
    if has_foreign_payload(dto) {
        return Err(corrupt(format!(
            "'{}' is a model group, not geometry or another document kind",
            dto.name
        )));
    }
    if dto.translation != [0.0, 0.0, 0.0] || dto.rotation != identity_rotation() {
        return Err(corrupt(format!(
            "'{}' is a model group with a non-identity transform",
            dto.name
        )));
    }
    if !valid_label(&group.label) {
        return Err(corrupt(format!(
            "'{}' has a model group label that is not 1-120 printable characters",
            dto.name
        )));
    }
    for (index, member) in group.members.iter().enumerate() {
        if member.is_empty() || group.members[..index].contains(member) {
            return Err(corrupt(format!(
                "model group '{}' has an empty or repeated member",
                dto.name
            )));
        }
    }
    Ok(())
}

/// Validate membership and names over the complete file before the first
/// world write.
pub(super) fn validate_members(entities: &[EntityDto]) -> Result<(), ProjectError> {
    let names: HashMap<&str, Vec<&EntityDto>> = {
        let mut names: HashMap<&str, Vec<&EntityDto>> = HashMap::new();
        for entity in entities {
            names.entry(entity.name.as_str()).or_default().push(entity);
        }
        names
    };
    let mut labels = HashMap::<&str, &str>::new();
    let mut orders = HashMap::<u32, &str>::new();
    let mut owners = HashMap::<&str, &str>::new();
    for dto in entities {
        let Some(group) = &dto.model_group else {
            continue;
        };
        if names
            .get(dto.name.as_str())
            .is_some_and(|rows| rows.len() != 1)
        {
            return Err(corrupt(format!(
                "model group stable key '{}' is duplicated in the file",
                dto.name
            )));
        }
        if let Some(other) = labels.insert(group.label.as_str(), dto.name.as_str()) {
            return Err(corrupt(format!(
                "model groups '{other}' and '{}' share the label '{}'",
                dto.name, group.label
            )));
        }
        for key in names.keys() {
            if *key != dto.name && *key == group.label {
                return Err(corrupt(format!(
                    "model group '{}' uses stable key '{key}' as its label",
                    dto.name
                )));
            }
        }
        if let Some(other) = orders.insert(group.order, dto.name.as_str()) {
            return Err(corrupt(format!(
                "model groups '{other}' and '{}' share display order {}",
                dto.name, group.order
            )));
        }
        for member in &group.members {
            let found = names.get(member.as_str());
            if found.is_none_or(|rows| {
                rows.len() != 1
                    || !matches!(rows[0].kind.unwrap_or(EntityKind::Model), EntityKind::Model)
                    || rows[0].fixture.is_some()
            }) {
                return Err(corrupt(format!(
                    "model group '{}' names member '{member}', which is not an ordinary part model of this file",
                    dto.name
                )));
            }
            if let Some(other) = owners.insert(member.as_str(), dto.name.as_str()) {
                return Err(corrupt(format!(
                    "model '{member}' belongs to model groups '{other}' and '{}' - a model belongs to one group only",
                    dto.name
                )));
            }
        }
    }
    Ok(())
}

/// Land a group row after all file checks passed.
pub(super) fn apply(
    world: &World,
    entity: &flecs_ecs::prelude::Entity,
    dto: Option<ModelGroupDto>,
) -> Result<(), ProjectError> {
    let group = dto.ok_or_else(|| corrupt("model group entity without its model_group"))?;
    entity.entity_view(world).set(ModelGroupDef {
        label: group.label,
        order: group.order,
        members: group.members,
    });
    Ok(())
}
