//! The source of a NEW operation when its creator names none (#8332):
//! a turning kind takes the one part of the document, every other kind
//! the stock. A lathe operation judged against the raw bar reads its
//! last pass on the part's face as a finish-envelope gouge (one nose
//! radius) and holds the post, and a profile ride follows the bar, not
//! the shoulders of the part. With no part, or with two or more, there
//! is no one part to take, and the stock stays: picking one of several
//! would be a guess. One door for the ribbon's quick-add and MCP
//! `add_operation` (#6882: the same request gives the same operation).
//!
//! Provenance: our own seed rule over this repo's model and stock-source
//! reads (`stock_source::judged`, decision 1094).

use flecs_ecs::prelude::World;

use crate::operation::{KindInfo, Section, SrcRef};
use crate::model;

/// The source of a new operation of kind `kind` (an index into
/// `KindInfo::ALL`): the one part for a turning kind, else the stock.
#[must_use]
pub fn seed_source(world: &World, kind: usize) -> SrcRef {
    let turning = KindInfo::ALL.get(kind).is_some_and(|k| k.section == Section::Turning);
    if !turning {
        return SrcRef::Stock;
    }
    let skip = crate::stock_source::stock_only_model(world);
    let mut parts = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| crate::stock_source::judged(world, e, skip) && crate::stock_source::has_body(world, e));
    match (parts.next(), parts.next()) {
        (Some((name, _)), None) => SrcRef::Entity(name),
        _ => SrcRef::Stock,
    }
}
