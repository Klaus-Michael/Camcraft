//! The scoped salt of #8134: a V-Carve with flat clearing whose
//! floor stepover leaves a full-depth rib is refused by name now, and one
//! with high ridges says so. The limit reads the resolved depth and the
//! outline, so each flat-cleared V-Carve cached before reads Stale once.
//! With flat clearing off, and in every other kind, the stamp stays.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Whether this op's outcome can have changed: flat clearing is on.
fn applies(_world: &World, _tool_name: &str, params: &OpParams) -> bool {
    matches!(params, OpParams::VCarve { flat_clear: true, .. })
}

/// Write the #8134 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"v-carve-floor-stepover-reach-8134");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FLOOR_STEPOVER_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FLOOR_STEPOVER_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    /// Whether the salt changes the stamp of `p` with the catalog `tool`.
    fn changes(tool: &str, p: &OpParams) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stamp = |before: bool| {
            SKIP_FLOOR_STEPOVER_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &part, p, "Op", None).expect("digest");
            SKIP_FLOOR_STEPOVER_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_flat_cleared_cache_saved_before_8134_reads_stale_and_no_other() {
        let carve = |on: bool| {
            let mut p = seed_params(OpType::VCarve.ordinal());
            if let OpParams::VCarve { flat_clear, .. } = &mut p {
                *flat_clear = on;
            }
            p
        };
        assert!(changes("CM-0600-90", &carve(true)), "flat clearing: stale");
        assert!(!changes("CM-0600-90", &carve(false)), "no flat clearing: kept");
        assert!(!changes("EM-0600-4FL", &seed_params(OpType::Pocket.ordinal())), "another kind: kept");
    }
}
