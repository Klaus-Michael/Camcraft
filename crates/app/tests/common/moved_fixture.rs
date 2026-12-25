//! #8605: a move of a fixture asks for a check of each operation that can cut
//! it, and the post judges nothing else until the user confirms it. So a test
//! that reads the gate after such a move confirms first: an empty list proves
//! nothing while the review waits (#8897). Provenance: our own review law.

use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{History, MarkOperationReviewed};
use camcraft_app::posting::verification_gate;
use flecs_ecs::prelude::World;

/// The move holds the post for `op`, by name. The user confirms the places.
pub fn confirm(world: &World, h: &mut History, op: &str) {
    let gate = verification_gate(world);
    assert!(gate.iter().any(|p| p.starts_with(op) && p.contains(LOOSE)), "the move holds {op}: {gate:?}");
    h.execute(world, MarkOperationReviewed::new(world, op).expect("a review waits"));
    let gate = verification_gate(world);
    assert!(!gate.iter().any(|p| p.contains("needs review")), "no review waits now: {gate:?}");
}
