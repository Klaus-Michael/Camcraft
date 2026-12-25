//! #5860: who still uses a model, asked in one place. The MCP
//! `delete_model` and both GUI deletes (Delete Selected, delete by name)
//! build their command through [`DeleteEntity::unreferenced`], so a model
//! that an operation or a from-model stock still names is refused the same
//! way by each caller, before any history entry.
//!
//! Provenance: our own code, moved from the MCP `delete_model` check
//! (#2444); no vendor material consulted.

use std::fmt;

use flecs_ecs::prelude::World;

use super::DeleteEntity;
use crate::commands::CommandError;
use crate::model;
use crate::operation::SrcRef;
use crate::stock::StockShape;

/// The first user of a named entity: what a deletion would leave dangling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelUser {
    /// An operation, by its label: its source, a selection pick or an area
    /// pick names the entity.
    Operation(String),
    /// A from-model stock (the document's or a setup's), by its name.
    Stock(String),
}

impl fmt::Display for ModelUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelUser::Operation(label) => write!(f, "operation '{label}'"),
            ModelUser::Stock(key) => write!(f, "stock '{key}'"),
        }
    }
}

impl ModelUser {
    /// The refusal of a deletion of `name`: the user and what to do first.
    #[must_use]
    pub fn refusal(&self, name: &str) -> String {
        match self {
            ModelUser::Operation(_) => {
                format!("model '{name}' is used by {self} - remove its model references first; nothing deleted")
            }
            ModelUser::Stock(_) => {
                format!("model '{name}' is used by {self} - change that stock's source first; nothing deleted")
            }
        }
    }
}

/// The first operation or from-model stock that names `name`, in document
/// order; `None` when a deletion leaves no reference dangling.
#[must_use]
pub fn user_of(world: &World, name: &str) -> Option<ModelUser> {
    for (key, entity) in model::named_entities(world) {
        if let Some(op) = model::operation_of(world, &entity) {
            let source = match &op.src {
                SrcRef::Stock => false,
                SrcRef::Entity(source) => source == name,
                SrcRef::Selection(picks) => picks.iter().any(|p| p.entity == name),
            };
            if source || op.area.picks().any(|p| p.entity == name) {
                return Some(ModelUser::Operation(model::operation_label(world, &key, &entity)));
            }
        }
        if matches!(model::stock_def_of(world, &entity), Some(StockShape::FromModel { source }) if source == name) {
            return Some(ModelUser::Stock(key));
        }
    }
    None
}

impl DeleteEntity {
    /// [`DeleteEntity::new`] for a deletion that the user or an agent asks
    /// for: refused by name while an operation or a from-model stock still
    /// uses the entity. An unknown name is `NotFound`, as in `new`.
    pub fn unreferenced(world: &World, name: &str) -> Result<Self, CommandError> {
        let command = Self::new(world, name)?;
        match user_of(world, name) {
            Some(user) => Err(CommandError::Needs(user.refusal(name))),
            None => Ok(command),
        }
    }
}
