//! #8880: a copy keeps its places, but the part can get another shape before
//! the paste: another document, or an update of the model. The pose is the
//! same then, so the places would stay with no word. Provenance: our own
//! geometry signature and review note laws.

use std::hash::Hasher;

use flecs_ecs::prelude::{Entity, World};

use super::bodies::{Part, can_cut};
use crate::schema::Operation;
use crate::{model, sketch};

/// The review note of a paste, or of a move to another setup; the user can clear it (`MarkOperationReviewed`).
pub const SHAPE: &str = "the part has another shape than the one that this operation was made on: check the places and the heights, or pick them again";

/// The bodies that an operation can cut, each with its shape. A stock stands
/// for the bodies in it: a turn of the part can fit a new box around the same
/// part, and that is not another shape.
#[derive(Clone)]
pub(super) struct Shapes(Vec<(String, Option<u64>)>);

impl Shapes {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let shaped = |body: String| {
            let shape = shape_of(world, &body);
            (body, shape)
        };
        Self(can_cut(world, op).into_iter().map(shaped).collect())
    }

    /// Ask for a review when a body of the copy has another shape here, or is
    /// not here. Where the places go from the one part to another one, the
    /// other one is read. A copy that had no body asks when there is one now:
    /// its places were made on none.
    pub(super) fn check(&self, world: &World, op: &Operation, (copied, now): (&Part, &Part), notes: &mut Vec<String>) {
        let here = |body: &str| match (copied, now) {
            (Part::One(old), Part::One(new)) if body == old => shape_of(world, new),
            _ => shape_of(world, body),
        };
        let first_body = self.0.is_empty() && !can_cut(world, op).is_empty();
        if (first_body || self.0.iter().any(|(body, shape)| here(body) != *shape)) && !notes.iter().any(|n| n == SHAPE) {
            notes.push(SHAPE.to_owned());
        }
    }
}

fn shape_of(world: &World, body: &str) -> Option<u64> {
    shape(world, &model::find_by_name(world, body)?)
}

/// The shape of a body or of a sketch, without its position and its turn.
pub(super) fn shape(world: &World, e: &Entity) -> Option<u64> {
    sketch::sketch_of(world, e).map_or_else(
        || model::geometry_signature(world, e),
        |sketch| {
            let mut h = std::hash::DefaultHasher::new();
            crate::operation::write_sketch_digest(&sketch, &mut h);
            Some(h.finish())
        },
    )
}
