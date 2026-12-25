//! The user's word that a gap under a fixture is right (#8329): one undo
//! step, for the gap that `fixture_stack` shows now and no other.
//!
//! Provenance: our own command over our own fixture marker.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::fixture_stack::{self, GapWord};
use crate::schema::FixtureDef;
use crate::{fixture, model};

/// Confirm the gap under one fixture.
pub struct ConfirmFixtureGap {
    name: String,
    word: GapWord,
    prev: FixtureDef,
    next: FixtureDef,
}

impl ConfirmFixtureGap {
    /// Refused by name: no such fixture, or no gap under it that waits for a
    /// word.
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let e = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let prev = fixture::def_of(world, &e).ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a fixture")))?;
        let gap = fixture_stack::gaps(world)
            .into_iter()
            .find(|g| g.fixture == name && !g.confirmed)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' has no gap under it that waits for a confirmation")))?;
        let next = FixtureDef { gap_word: Some(gap.word.clone()), ..prev.clone() };
        Ok(Self { name: name.to_owned(), word: gap.word, prev, next })
    }

    /// What the word stands for.
    #[must_use]
    pub fn word(&self) -> &GapWord {
        &self.word
    }

    fn write(&self, world: &World, def: &FixtureDef) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).set(def.clone());
        }
    }
}

impl Command for ConfirmFixtureGap {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}
