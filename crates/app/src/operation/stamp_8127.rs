//! The scoped salt of #8127. A Face with a stepover wider than its tool
//! clears in one row is refused by name now, where it was cut with ribs left
//! standing; and a tool whose flat at the tip is narrower than its diameter
//! (a lead angle, a corner radius) can lay its edge rows elsewhere. A cache
//! made before is that older program, so it reads Stale once. A Face with a
//! square end mill at a stepover it clears keeps its stamp, and so does
//! every other kind.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether this op is a Face that #8127 refuses or can lay differently.
fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    let OpParams::Face { stepover, .. } = params else { return false };
    model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| *stepover > t.face_width() || t.face_width() < t.diameter)
}

/// Write the #8127 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"face-stepover-reach-8127");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FACE_STEPOVER_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FACE_STEPOVER_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateIndexableMill, History, ImportModel};
    use crate::component_library::builtins;
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::tools::{Tool, ToolKind};

    #[test]
    fn a_ribbed_face_cache_saved_before_8127_reads_stale_and_no_other() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let mill = |name: &str| crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("end mill");
        for name in ["EM-0200-2FL", "EM-0300-2FL"] {
            h.execute(&world, AddTool::new(&world, name, mill(name)).expect("tool"));
        }
        let bull = Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..mill("EM-1000-4FL") };
        h.execute(&world, AddTool::new(&world, "Bull", bull).expect("bull nose"));
        let part_of = |id: &str| builtins().into_iter().find(|c| c.component.id() == id).expect("built-in");
        let (body, insert) = (part_of("builtin:body:face-mill-50-se1204"), part_of("builtin:insert:SEHT120408"));
        h.execute(&world, CreateIndexableMill::new(&world, "FM45", &body, Some(&insert), 4, &[]).expect("face mill"));
        let part = SrcRef::Entity("part".into());
        let stamp = |tool: &str, p: &OpParams, before: bool| {
            SKIP_FACE_STEPOVER_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &part, p, "Op", None).expect("digest");
            SKIP_FACE_STEPOVER_SALT.with(|c| c.set(false));
            s
        };
        // The seeded 3 mm stepover, on a 2 mm and a 3 mm tool.
        let face = seed_params(OpType::Face.ordinal());
        assert_ne!(stamp("EM-0200-2FL", &face, true), stamp("EM-0200-2FL", &face, false), "ribs: stale");
        assert_eq!(stamp("EM-0300-2FL", &face, true), stamp("EM-0300-2FL", &face, false), "at the limit: kept");
        // A flat narrower than the diameter: the edge rows can move.
        for tool in ["FM45", "Bull"] {
            assert_ne!(stamp(tool, &face, true), stamp(tool, &face, false), "{tool}: stale");
        }
        let pocket = seed_params(OpType::Pocket.ordinal());
        for tool in ["EM-0200-2FL", "FM45"] {
            assert_eq!(stamp(tool, &pocket, true), stamp(tool, &pocket, false), "{tool}, another kind: kept");
        }
    }
}
