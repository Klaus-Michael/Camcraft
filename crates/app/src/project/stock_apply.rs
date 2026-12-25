//! Apply a loaded `EntityKind::Stock` DTO onto its spawned ECS entity.
//! Provenance: our own project loader (`project::apply`).

use std::collections::HashSet;

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::schema::StockDef;
use crate::stock::{self, StockShape};

use super::wire::{corrupt, dto_to_facets};
use super::{EntityDto, ProjectError};

pub(super) fn apply(
    world: &World,
    entity: &Entity,
    dto: &mut EntityDto,
    model_names: &HashSet<String>,
    notes: &mut Vec<String>,
) -> Result<(), ProjectError> {
    // validate_kind already refused these; Result, never unwrap.
    let shape = dto
        .stock
        .take()
        .ok_or_else(|| corrupt("stock entity without parameters"))?
        .to_shape();
    let facets = match &shape {
        StockShape::FromModel { .. } => dto_to_facets(
            dto.facets
                .take()
                .ok_or_else(|| corrupt("from-model stock is missing its facets"))?,
        ),
        _ => stock::stock_mesh(&shape)
            .filter(|f| !f.is_empty())
            .ok_or_else(|| corrupt("stock mesh regeneration failed"))?,
    };
    model::set_facets(world, entity, facets.into());
    // The same UNCONDITIONAL pin as the Model arm (#340): every SetStock
    // lands facets and moves the counter, the save writes it, so the load
    // must end where the file left it. An absent key (0) puts back what that
    // file remembered.
    model::set_rev(world, entity, dto.rev);
    // #1056: a model copy carries its source's flag itself; a parametric
    // block is meshed here, never coarse.
    if matches!(shape, StockShape::FromModel { .. }) {
        crate::model_fidelity::set_with_reason(
            world,
            entity,
            crate::model_fidelity::loaded(dto.coarse_mm, dto.fidelity_unknown),
            dto.file_tolerance,
            dto.coarse_cause,
        );
        // #1700: and its source's hole; validate_kind refused a hole without the mark.
        crate::mesh_open::set(world, entity, dto.mesh_open.as_deref());
    }
    entity.entity_view(world).set(StockDef {
        shape: shape.clone(),
    });
    if dto.copied_stock {
        entity.entity_view(world).add(crate::schema::CopiedStock);
    }
    // #2015: the word was judged at parse (StockMaterialWord).
    crate::stock_material::land_entity(world, entity, dto.stock_material.map(|w| w.0));
    // #1094: the mark lands only on a from-model stock, naming its source;
    // anywhere else it means nothing and is dropped. The print is the mark's
    // check (third review): no print, no mark - read as unmarked with a note,
    // never trusted.
    if let (true, StockShape::FromModel { source }) = (dto.raw_stock_only, &shape) {
        let print = dto.raw_stock_print.as_deref().and_then(crate::stock_print::from_text);
        match print {
            Some(print) if model_names.contains(source) => {
                entity.entity_view(world).set(crate::schema::StockSourceOnly {
                    source: source.clone(),
                    print,
                    incoming_stock_print: None,
                });
            }
            Some(_) => notes.push(format!(
                "'{}' was marked raw stock only, but its source model '{source}' is not in the file - read as unmarked",
                dto.name
            )),
            None => notes.push(format!(
                "'{}' was marked raw stock only without the fingerprint of '{source}' it was set on - read as unmarked; tick \"{}\" again if it is raw stock",
                dto.name,
                crate::stock_source::RAW_STOCK_ONLY
            )),
        }
    }
    Ok(())
}
