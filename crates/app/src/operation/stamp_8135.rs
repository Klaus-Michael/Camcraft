//! The scoped salt of #8135: a Slot Undercut whose stepover leaves a strip
//! between two passes is refused by name now, where it was cut with the
//! strip left standing, and a lollipop's passes name high ridges. A cache
//! made before holds the old program, so it reads Stale once. Every other
//! Slot Undercut, and every other kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use camcraft_tools::undercut::{Head, Undercut};
use flecs_ecs::prelude::World;

use super::OpParams;
use crate::machining2d::undercut_step_limit;
use crate::model;

/// Whether this op's outcome can have changed. The whole head sets the
/// limit here: shallow material only widens a dovetail's limit, and a
/// ball with more than one pass can have the new note.
fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    let OpParams::SlotUndercut(op) = params else { return false };
    let Some(tool) = model::find_by_name(world, tool_name).and_then(|e| model::tool_of(world, &e)) else { return false };
    Undercut::of(&tool).is_some_and(|c| {
        let gap = op.stepover.min(op.width * 0.5 - c.r);
        gap > 1e-9 && (c.head == Head::Ball || gap > undercut_step_limit(&c, None))
    })
}

/// Write the #8135 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"undercut-stepover-reach-8135");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_UNDERCUT_STEPOVER_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_UNDERCUT_STEPOVER_SALT.with(std::cell::Cell::get)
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
    use crate::tools::ToolKind;

    #[test]
    fn a_strip_leaving_cache_saved_before_8135_reads_stale_and_no_other() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        for (name, kind, d) in [("T10", ToolKind::TSlot, 10.0), ("L10", ToolKind::Lollipop, 10.0)] {
            let tool = camcraft_tools::undercut::cutter(kind, d, 5.0, 4.0, 30.0, 0.0);
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        // #8135 rework: a disc with a corner radius reads its flat.
        let mut rounded = camcraft_tools::undercut::cutter(ToolKind::TSlot, 10.0, 5.0, 4.0, 30.0, 0.0);
        rounded.corner_r = 1.0;
        h.execute(&world, AddTool::new(&world, "T10R1", rounded).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let changes = |tool: &str, p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_UNDERCUT_STEPOVER_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, tool, &part, p, "Op", None).expect("digest");
                SKIP_UNDERCUT_STEPOVER_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let cut = |w: f64, step: f64| {
            let mut p = seed_params(OpType::SlotUndercut.ordinal());
            if let OpParams::SlotUndercut(op) = &mut p {
                (op.width, op.stepover) = (w, step);
            }
            p
        };
        assert!(changes("T10", &cut(40.0, 12.0)), "strips: stale");
        assert!(!changes("T10", &cut(40.0, 10.0)), "at the limit: kept");
        assert!(!changes("T10", &cut(20.0, 40.0)), "no strip can stand: kept");
        assert!(changes("T10R1", &cut(40.0, 9.0)), "a strip at the floor: stale");
        assert!(!changes("T10R1", &cut(40.0, 8.0)), "at the flat: kept");
        assert!(changes("L10", &cut(40.0, 3.0)), "a ball's ridges can be named: stale");
        assert!(!changes("L10", &cut(10.0, 3.0)), "one pass: kept");
        assert!(!changes("T10", &seed_params(OpType::Slot.ordinal())), "another kind: kept");
    }
}
