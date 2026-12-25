//! The scoped salt of #8540: a 2D Pocket under Waterline, Zigzag or Auto
//! refuses by name now a stepover wider than the flat at the tip of its tool
//! clears at the floor. Auto reads the limit of the rings at half a
//! stepover and under, where `PocketStrategy::resolve` lays the rings of
//! Waterline on a round outline, and the limit of the rows above it. With
//! rest machining on, `machining2d::rest_strategy` maps Auto to the rings of
//! Waterline at every stepover, so there Auto reads the ring limit
//! everywhere. A cache made before with such a stepover reads Stale once. A tool that is
//! flat over its whole diameter, and every other strategy, stepover and
//! kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8136
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Write the #8540 salt into `h` where the limit moved.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let moved = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| super::waterline_reach::pocket_too_wide(&t, params));
    if moved {
        h.write(b"pocket2d-stepover-reach-8540");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History};
    use crate::machining2d::{PocketStrategy, RestParams, RestSource};
    use crate::operation::{OpType, seed_params};

    fn salted(tool: &str, how: PocketStrategy, step: f64) -> bool {
        salted_with(tool, how, step, None)
    }

    /// The entered 14 mm previous tool of the rest rows (comment
    /// 8051757864): rest on, `machining2d::rest_strategy` maps Auto to the
    /// rings of Waterline at every stepover.
    fn salted_rest(tool: &str, how: PocketStrategy, step: f64) -> bool {
        salted_with(
            tool,
            how,
            step,
            Some(RestParams {
                source: RestSource::EnteredTool,
                previous_tool_diameter: 14.0,
                previous_corner_radius: 0.0,
                previous_stock_to_leave: 0.5,
                allowance: 0.0,
            }),
        )
    }

    fn salted_with(tool: &str, how: PocketStrategy, step: f64, rest: Option<RestParams>) -> bool {
        let world = crate::world::new_world();
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        History::default().execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let mut p = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { strategy, stepover, rest: r, .. } = &mut p {
            (*strategy, *stepover, *r) = (how, step, rest);
        }
        let mut h = std::hash::DefaultHasher::new();
        write(&world, tool, &p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    #[test]
    fn only_a_pocket2d_stepover_over_the_limit_of_its_tip_reads_stale() {
        use PocketStrategy::{Auto, OffsetRings, Waterline, Zigzag};
        // The rings of the bull-nose take half its 4 mm flat; its rows take
        // the whole flat.
        assert!(salted("BB-0600-R1", Zigzag, 4.01) && !salted("BB-0600-R1", Zigzag, 4.0), "the rows");
        assert!(salted("BB-0600-R1", Waterline, 2.01) && !salted("BB-0600-R1", Waterline, 2.0), "the rings");
        // Auto at half a stepover and under lays the rings: the ring limit
        // is the law there.
        assert!(salted("BB-0600-R1", Auto, 2.01) && !salted("BB-0600-R1", Auto, 2.0), "the Auto rings");
        // Auto over half the diameter lays the rows: the flat is the law.
        assert!(salted("BB-0600-R1", Auto, 4.01), "the Auto rows over the flat");
        assert!(!salted("BB-0600-R1", Auto, 3.01) && !salted("BB-0600-R1", Auto, 4.0), "the Auto rows within the flat");
        // A square end mill is flat over its whole diameter: its rows keep
        // the planner's limit (#8407).
        assert!(!salted("EM-0600-4FL", Zigzag, 6.0) && !salted("EM-0600-4FL", Auto, 3.0), "a square end mill keeps its stamp");
        // The load strategies step by optimal load (#5619): this salt does
        // not touch them.
        assert!(!salted("BB-0600-R1", OffsetRings, 6.0), "the load strategies");
    }

    #[test]
    fn rest_maps_auto_to_the_rings_in_the_stamp() {
        use PocketStrategy::{Auto, Zigzag};
        // With rest on, Auto lays the rings of Waterline at every stepover
        // (`machining2d::rest_strategy`): the ring limit is the law there,
        // and Zigzag keeps the rows law (rest maps it to itself).
        assert!(salted_rest("BB-0600-R1", Auto, 3.5) && !salted_rest("BB-0600-R1", Auto, 2.0), "the Auto rings under rest");
        assert!(salted_rest("EM-0600-4FL", Auto, 3.5) && !salted_rest("EM-0600-4FL", Auto, 3.0), "the square end mill's rings under rest");
        assert!(salted_rest("BB-0600-R1", Zigzag, 4.01) && !salted_rest("BB-0600-R1", Zigzag, 4.0), "Zigzag keeps the rows law under rest");
    }

    #[test]
    fn the_3d_kinds_keep_their_own_salts() {
        // #8407 salts the rows of the 3D kinds; #8540 does not salt them twice.
        let world = crate::world::new_world();
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BB-0600-R1").map(|(_, t)| t).expect("catalog");
        History::default().execute(&world, AddTool::new(&world, "BB-0600-R1", t).expect("tool"));
        let mut p = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { strategy, stepover, .. } = &mut p {
            (*strategy, *stepover) = (PocketStrategy::Zigzag, 6.0);
        }
        let mut h = std::hash::DefaultHasher::new();
        write(&world, "BB-0600-R1", &p, &mut h);
        assert_eq!(h.finish(), std::hash::DefaultHasher::new().finish(), "a 3D kind does not read the #8540 salt");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8540::write(world, tool_name, params, &mut h)"));
    }
}