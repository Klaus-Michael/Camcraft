//! The scoped salt of #8279: the arc entry of a 2D Contour beside a wall
//! ends its rapid at the plunge height over the stock, where it ended on
//! the stock top. The path moves on unchanged inputs, so a cache made
//! before reads Stale once. The first level takes the entry and the deeper
//! levels the transition, so the salt reads the two. A plunge height of 0
//! keeps the path, and so the stamp; every other entry and kind does too.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7442 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether this op can hold a wall-side arc entry whose rapid moved.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { entry, links, .. } = params else {
        return false;
    };
    (*entry == Entry3D::Arc || links.arm(*entry) == Entry3D::Arc) && links.approach.plunge_height > 0.0
}

/// Write the #8279 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-arc-entry-rapid-stop-8279");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ARC_ENTRY_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ARC_ENTRY_SALT.with(std::cell::Cell::get)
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

    const TOOL: &str = "BN-0600";

    fn world() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        world
    }

    fn contour(first: Entry3D, transition: Option<Entry3D>, plunge_height: f64) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { entry, links, .. } = &mut p else {
            unreachable!("the seed of a 2D Contour");
        };
        *entry = first;
        links.transition = transition;
        links.approach.plunge_height = plunge_height;
        p
    }

    #[test]
    fn a_cache_saved_before_8279_reads_stale_for_a_contour_with_an_arc_entry_only() {
        let world = world();
        let part = SrcRef::Entity("part".into());
        let moves = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_ARC_ENTRY_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, TOOL, &part, p, "Op", None).expect("digest");
                SKIP_ARC_ENTRY_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let (arc, plunge) = (Entry3D::Arc, Entry3D::Plunge);
        assert!(moves(&contour(arc, None, 2.0)), "an arc entry reads stale");
        assert!(moves(&contour(arc, Some(plunge), 2.0)), "an arc on the first level only reads stale");
        assert!(moves(&contour(plunge, Some(arc), 2.0)), "an arc transition reads stale");
        assert!(!moves(&contour(arc, None, 0.0)), "a plunge height of 0 keeps its path and stamp");
        assert!(!moves(&contour(plunge, None, 2.0)), "a plunge entry keeps its stamp");
        assert!(!moves(&seed_params(OpType::Pocket.ordinal())), "a 2D Pocket keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8279::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
