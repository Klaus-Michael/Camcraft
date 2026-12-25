//! World construction: one blessed entry point so schema registration can
//! never be forgotten in a new binary.
//!
//! Provenance: our own wrapper over flecs_ecs; the first-world race note
//! below comes from reading the vendored flecs C source (MIT), #379.

use flecs_ecs::core::ecs_os_api;
/// ECS types a reader names through this crate: the #6442 refusal field
/// reads an operation's state without naming a vendor path in the UI tree.
pub use flecs_ecs::{core::EntityViewGet, prelude::{Entity, World}};
use std::sync::Once;

use crate::schema;

/// Every world goes through here: no other code may call `World::new`
/// (a world made elsewhere on another thread would bring back #379).
pub fn new_world() -> World {
    init_flecs_os_api();
    // #321: a new document starts with no carried body cached.
    crate::rest::clear_carried_cache();
    crate::held_stock::clear();
    // #5933, #6629: a closed document's meshes leave the kept answers.
    forget_closed_document();
    let world = World::new();
    schema::register_schema(&world);
    world.component::<crate::fixture_clearance::FixtureClearanceThreshold>();
    world
}

/// The blank document (#6880): a fresh [`new_world`], so every document
/// singleton (units, machine, post, post options, program info, active
/// setup, work offset, component table, material, ribbon pins, and any
/// added later) is at its default by construction, never by a list kept
/// by hand. Nothing carries over: the user's theme and colour vision live
/// in the session (`app::prefs::SessionPrefs`, #6893), not in a world.
/// The UI's New and MCP's `new_document` call this one function; the
/// caller drops the old world and its history.
#[must_use]
pub fn blank_document() -> World {
    new_world()
}

/// Drop every kept answer that names a released mesh: the model bounds
/// in a setup's frame (#5933), the selection Z span (#6629) and the findings of
/// the seat check. Call it
/// after a closed or replaced document's world and history let go of
/// their meshes, so no `Weak` keeps a dead allocation until a later
/// lookup.
pub fn forget_closed_document() {
    crate::setup_align::prune_bounds_memo();
    crate::operation::prune_picks_z_memo();
    crate::seat_check::forget();
}

/// Whether any kept answer still names the mesh allocation `w` points
/// at (the lifecycle pins of the UI, #6629).
#[doc(hidden)]
#[must_use]
pub fn holds_kept_mesh(w: &std::sync::Weak<[crate::geometry::Triangle]>) -> bool {
    crate::setup_align::bounds_memo_holds(w) || crate::operation::picks_z_memo_holds(w) || crate::seat_check::keeps(w)
}

/// Fill in flecs' process-global OS API (malloc, free, abort, the clock)
/// once, before any world exists.
///
/// flecs fills that struct in without a lock on the first world.
/// `flecs_ecs::ecs_os_api::ensure_initialized` claims it under a mutex,
/// but writes it after the mutex is released. Meanwhile `ecs_mini` (the
/// C side of `World::new`) copies the struct and writes it back. So a
/// second thread building its first world at that moment could copy a
/// half-written struct. Then `ecs_mini` aborted (ECS_MISSING_OS_API) or
/// called a NULL hook (SIGSEGV). Under load, the test binaries that
/// build worlds on many threads crashed this way about once in 170
/// runs (#379).
///
/// Once the first initialisation has finished, flecs marks the API
/// initialised. After that, a world's construction only reads it (the
/// write-back is refused). So finishing it once here, while every
/// other caller waits, closes the race. `ensure_initialized` can panic
/// only if its own mutex is poisoned, and nothing else takes that mutex.
fn init_flecs_os_api() {
    static FLECS_OS_API: Once = Once::new();
    FLECS_OS_API.call_once(ecs_os_api::ensure_initialized);
}

#[cfg(test)]
mod tests {
    /// #379: no source of this crate but this module builds a world
    /// itself; each world goes through [`super::new_world`].
    #[test]
    fn only_new_world_builds_a_world() {
        fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).expect("the source folder").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, hits);
                } else if path.extension().is_some_and(|x| x == "rs") && !path.ends_with("src/world.rs") {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    if text.contains(concat!("World", "::new()")) {
                        hits.push(path.display().to_string());
                    }
                }
            }
        }
        let mut hits = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut hits);
        assert!(hits.is_empty(), "a world built past new_world: {hits:?}");
    }
}
