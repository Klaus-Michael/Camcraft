//! Document- and setup-level fixture clearance warning threshold (#7223).
//!
//! Provenance: our own document setting singleton; no vendor material.

use std::collections::BTreeMap;

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::*;

use crate::commands::{Command, CommandError};
use crate::setup;

/// Default minimum-clearance warning threshold (mm; ~0.020 in).
pub const DEFAULT_THRESHOLD_MM: f64 = 0.5;
/// Upper sanity cap for a configured clearance threshold (mm).
pub const MAX_THRESHOLD_MM: f64 = 1000.0;

/// Document- and setup-level clearance warning thresholds (mm), stored as
/// a Flecs singleton on the world. Absent or `None` uses [`DEFAULT_THRESHOLD_MM`].
#[derive(Component, Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FixtureClearanceThreshold {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub setups: BTreeMap<String, f64>,
}

impl FixtureClearanceThreshold {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.document_mm.is_none() && self.setups.is_empty()
    }
}

/// Validate a user-supplied clearance threshold (mm).
pub fn validate_threshold(mm: f64) -> Result<f64, String> {
    if !mm.is_finite() || !(0.0..=MAX_THRESHOLD_MM).contains(&mm) {
        return Err(format!(
            "fixture clearance threshold must be between 0 and {MAX_THRESHOLD_MM} mm, got {mm}"
        ));
    }
    Ok(mm)
}

/// Read the stored threshold singleton (clone).
#[must_use]
pub fn stored_thresholds(world: &World) -> FixtureClearanceThreshold {
    world
        .try_get::<&FixtureClearanceThreshold>(|t| t.clone())
        .unwrap_or_default()
}

/// Replace the stored threshold singleton (project loader / reset).
pub fn set_stored_thresholds(world: &World, next: FixtureClearanceThreshold) {
    world.set(next);
}

/// Effective clearance warning threshold (mm) for `declared` setup context:
/// setup override, else document override, else [`DEFAULT_THRESHOLD_MM`].
#[must_use]
pub fn threshold_of(world: &World, declared: Option<&str>) -> f64 {
    let t = stored_thresholds(world);
    if let Some(s) = setup::effective(world, declared)
        && let Some(&mm) = t.setups.get(&s)
        && validate_threshold(mm).is_ok()
    {
        return mm;
    }
    t.document_mm
        .filter(|&mm| validate_threshold(mm).is_ok())
        .unwrap_or(DEFAULT_THRESHOLD_MM)
}

/// Set or clear the clearance warning threshold for the document (`setup == None`)
/// or a declared setup (`setup == Some(name)`). `mm == None` resets to default / follow.
pub fn set_threshold(world: &World, setup_name: Option<&str>, mm: Option<f64>) -> Result<f64, String> {
    if let Some(s) = setup_name
        && !setup::exists(world, s)
    {
        return Err(format!("no setup named '{s}' in this document"));
    }
    let validated = mm.map(validate_threshold).transpose()?;
    let mut cur = stored_thresholds(world);
    match (setup_name, validated) {
        (Some(s), Some(v)) => { cur.setups.insert(s.to_owned(), v); }
        (Some(s), None) => { cur.setups.remove(s); }
        (None, v) => { cur.document_mm = v; }
    }
    world.set(cur);
    Ok(threshold_of(world, setup_name))
}

/// Undoable command to set or reset the document/setup fixture clearance
/// warning threshold (#7223).
#[derive(Debug)]
pub struct SetFixtureClearanceThreshold {
    prev: FixtureClearanceThreshold,
    next: FixtureClearanceThreshold,
}

impl SetFixtureClearanceThreshold {
    pub fn new(world: &World, setup_name: Option<&str>, mm: Option<f64>) -> Result<Self, CommandError> {
        if let Some(s) = setup_name
            && !setup::exists(world, s)
        {
            return Err(CommandError::NotFound(format!("no setup named '{s}' in this document")));
        }
        let validated = mm.map(validate_threshold).transpose().map_err(CommandError::Invalid)?;
        let prev = stored_thresholds(world);
        let mut next = prev.clone();
        match (setup_name, validated) {
            (Some(s), Some(v)) => { next.setups.insert(s.to_owned(), v); }
            (Some(s), None) => { next.setups.remove(s); }
            (None, v) => { next.document_mm = v; }
        }
        Ok(Self { prev, next })
    }
}

impl Command for SetFixtureClearanceThreshold {
    fn apply(&self, world: &World) {
        world.set(self.next.clone());
    }

    fn invert(&self, world: &World) {
        world.set(self.prev.clone());
    }
}
