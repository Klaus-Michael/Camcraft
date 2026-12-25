//! The scoped salt of #7498: the 3D ladder's vertical feed from the rapid
//! margin onto a helix, ramp or arc entry's start plane
//! (`machining3d::descent_retry::rapid_to_descent`) runs at the plunge
//! feed now, where it ran at the ramp or cutting feed. The F word moves on
//! unchanged inputs, so a cache made before reads Stale once. Every op that
//! runs that ladder is salted (3D Pocket, Multi-Axis Rough, Rotary Offset):
//! the entry can also come from the link transition or the tool, which the
//! params alone do not show. Every other kind keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op runs the 3D ladder's entries.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. } | OpParams::RotaryOffset { .. })
}

/// Write the #7498 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ladder-entry-descent-plunge-feed-7498");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ENTRY_DESCENT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ENTRY_DESCENT_SALT.with(std::cell::Cell::get)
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

    fn world() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
        world
    }

    #[test]
    fn a_cache_saved_before_7498_reads_stale_for_the_ladder_kinds_only() {
        let world = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_ENTRY_DESCENT_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "BN-0600", &part, p, "Op", None).expect("digest");
            SKIP_ENTRY_DESCENT_SALT.with(|c| c.set(false));
            s
        };
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryOffset] {
            let p = seed_params(kind.ordinal());
            assert!(applies(&p), "{kind:?} runs the ladder");
            assert_ne!(stamp(&p, true), stamp(&p, false), "a {kind:?} cache saved before reads stale");
        }
        for kind in [OpType::Pocket, OpType::Contour, OpType::RotaryFlow] {
            let p = seed_params(kind.ordinal());
            assert_eq!(stamp(&p, true), stamp(&p, false), "a {kind:?} keeps its stamp");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7498::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
