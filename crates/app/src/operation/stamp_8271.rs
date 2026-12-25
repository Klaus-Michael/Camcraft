//! The scoped salt of #8271. A Face whose tool cuts flat on less than its
//! diameter (a corner radius, a lead angle) now states what that leaves above
//! Cut Z as lost coverage. A cache made before can read `ok` with that
//! material there, so it reads Stale once. Every other Face keeps its stamp,
//! and so does every other kind.
//! Provenance: our own staleness design (`stamp`, the #8127 pattern); no
//! vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether this op is a Face with a flat narrower than its tool.
fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    matches!(params, OpParams::Face { .. })
        && model::find_by_name(world, tool_name)
            .and_then(|e| model::tool_of(world, &e))
            .is_some_and(|t| t.face_width() < t.diameter)
}

/// Write the #8271 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"face-flat-rest-8271");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FACE_FLAT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FACE_FLAT_SALT.with(std::cell::Cell::get)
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
    use crate::tools::{Tool, ToolKind};

    #[test]
    fn a_bull_nose_face_cache_saved_before_8271_reads_stale_and_no_other() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let flat = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("end mill");
        let bull = Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..flat.clone() };
        for (name, tool) in [("Flat", flat), ("Bull", bull)] {
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let moved = |tool: &str, op: OpType| {
            let (part, params) = (SrcRef::Entity("part".into()), seed_params(op.ordinal()));
            let stamp = |before: bool| {
                SKIP_FACE_FLAT_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, tool, &part, &params, "Op", None).expect("digest");
                SKIP_FACE_FLAT_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        assert!(moved("Bull", OpType::Face), "the note can be missing: stale");
        assert!(!moved("Flat", OpType::Face), "a square end mill: kept");
        assert!(!moved("Bull", OpType::Pocket), "another kind: kept");
    }
}
