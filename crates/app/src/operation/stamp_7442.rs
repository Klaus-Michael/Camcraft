//! The scoped salt of #7442: a 2D Chamfer with a retract plane rapids its
//! first entry to that plane and feeds only from there, where it fed down
//! from clearance. The path moves on unchanged inputs, so a cache made
//! before reads Stale once. A chamfer without a retract plane keeps its
//! path, and so its stamp; every other kind does too.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op's entry moved: a 2D Chamfer that states a retract plane.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Chamfer2D { retract_z: Some(_), .. })
}

/// Write the #7442 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"chamfer-entry-retract-plane-7442");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_CHAMFER_ENTRY_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CHAMFER_ENTRY_SALT.with(std::cell::Cell::get)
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
    use crate::operation::{Height, OpType, SrcRef, current_stamp, seed_params};

    const CONE: &str = "CM-0600-90";

    fn world() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("cone");
        h.execute(&world, AddTool::new(&world, CONE, tool).expect("tool"));
        world
    }

    fn with_retract(mut p: OpParams, z: Option<f64>) -> OpParams {
        match &mut p {
            OpParams::Chamfer2D { retract_z, .. } | OpParams::Pocket { retract_z, .. } => *retract_z = z.map(Height::fixed),
            _ => unreachable!("only the two kinds under test"),
        }
        p
    }

    #[test]
    fn a_cache_saved_before_7442_reads_stale_for_a_chamfer_with_a_retract_plane_only() {
        let world = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_CHAMFER_ENTRY_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, CONE, &part, p, "Op", None).expect("digest");
            SKIP_CHAMFER_ENTRY_SALT.with(|c| c.set(false));
            s
        };
        let chamfer = seed_params(OpType::Chamfer2D.ordinal());
        let set = with_retract(chamfer.clone(), Some(12.0));
        assert_ne!(stamp(&set, true), stamp(&set, false), "a chamfer with a retract plane reads stale");
        let unset = with_retract(chamfer, None);
        assert_eq!(stamp(&unset, true), stamp(&unset, false), "a chamfer without one keeps its stamp");
        let pocket = with_retract(seed_params(OpType::Pocket.ordinal()), Some(12.0));
        assert_eq!(stamp(&pocket, true), stamp(&pocket, false), "a 2D Pocket keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7442::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
