//! The scoped salt of #8407: a 3D Pocket, Rotary Offset or Multi-Axis Rough
//! under Zigzag or Auto refuses by name now a stepover wider than the tip of
//! its tool clears.
//! A cache made before with such a stepover reads Stale once. A tool that is
//! flat over its whole diameter, and every other strategy, stepover and
//! kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8136
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Write the #8407 salt into `h` where the limit moved.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let moved = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| super::waterline_reach::rows_too_wide(&t, params));
    if moved {
        h.write(b"row-stepover-reach-8407");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History};
    use crate::machining2d::PocketStrategy;
    use crate::operation::{OpType, seed_params};

    fn salted(tool: &str, kind: OpType, how: PocketStrategy, step: f64) -> bool {
        let world = crate::world::new_world();
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        History::default().execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket3D { strategy, stepover, .. }
        | OpParams::RotaryOffset { strategy, stepover, .. }
        | OpParams::MultiAxisRough { strategy, stepover, .. } = &mut p
        {
            (*strategy, *stepover) = (how, step);
        }
        let mut h = std::hash::DefaultHasher::new();
        write(&world, tool, &p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    #[test]
    fn only_rows_over_the_limit_of_a_shaped_tip_read_stale() {
        use PocketStrategy::{Auto, OffsetRings, Waterline, Zigzag};
        // Kind, tool, the limit of its rings (its rows take two times it).
        for (kind, tool, rings) in [
            (OpType::Pocket3D, "BB-0600-R1", 2.0),
            (OpType::Pocket3D, "BN-0600", 1.8),
            (OpType::RotaryOffset, "BN-0600", 1.8),
            (OpType::MultiAxisRough, "BN-0600", 1.8),
        ] {
            let on = |how, step| salted(tool, kind, how, step);
            for how in [Zigzag, Auto] {
                assert!(on(how, 2.0 * rings + 0.01) && !on(how, 2.0 * rings), "{kind:?} {tool}: {how:?}");
            }
            assert!(!on(Waterline, 6.0) && !on(OffsetRings, 6.0), "{kind:?} {tool}: another strategy");
        }
        for how in [Zigzag, Auto] {
            assert!(!salted("EM-0600-4FL", OpType::Pocket3D, how, 6.0), "a square end mill keeps its stamp");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8407::write(world, tool_name, params, &mut h)"));
    }
}
