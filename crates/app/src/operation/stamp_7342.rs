//! The scoped salt of #7342: a Rotary Flow that states a tool lean
//! (lead or lag) together with a lateral shift is refused at generate
//! now, where the kernel used to stack the two. A cache made before is
//! that stacked program, so it reads Stale once and regenerate refuses
//! it by name. And the kernel poses a lean anew (#7342's second part):
//! the tool turns to the first cut pose in the air, plunges and retracts
//! under the cut pose, and a one-rotary machine's lead turns about the
//! rotary - so a Rotary Flow with any lead or lag carries a second salt,
//! and its old cache reads Stale too. Every other stamp - a shift alone,
//! no lean, any other kind - stays the same.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #6168 / #7117 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a Rotary Flow with a lean and a shift both set.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::RotaryFlow { lead_deg, lag_deg, lateral_shift, .. }
        if (*lead_deg != 0.0 || *lag_deg != 0.0) && *lateral_shift != 0.0)
}

/// Whether this op is a Rotary Flow with a lead or lag (the new poses).
pub(super) fn applies_pose(params: &OpParams) -> bool {
    matches!(params, OpParams::RotaryFlow { lead_deg, lag_deg, .. } if *lead_deg != 0.0 || *lag_deg != 0.0)
}

/// Write the #7342 salts into `h` where [`applies`] and
/// [`applies_pose`] hold.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if skip_salt() {
        return;
    }
    if applies(params) {
        h.write(b"rotary-flow-lean-or-shift-7342");
    }
    if applies_pose(params) {
        h.write(b"rotary-flow-lean-pose-7342");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_LEAN_OR_SHIFT_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_LEAN_OR_SHIFT_SALT.with(std::cell::Cell::get)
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

    fn flow(lead: f64, lag: f64, shift: f64) -> OpParams {
        let mut p = seed_params(OpType::RotaryFlow.ordinal());
        if let OpParams::RotaryFlow { lead_deg, lag_deg, lateral_shift, .. } = &mut p {
            (*lead_deg, *lag_deg, *lateral_shift) = (lead, lag, shift);
        }
        p
    }

    fn world() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
        world
    }

    #[test]
    fn a_cache_saved_before_7342_with_a_lean_reads_stale() {
        let world = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_LEAN_OR_SHIFT_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "BN-0600", &part, p, "Op", None).expect("digest");
            SKIP_LEAN_OR_SHIFT_SALT.with(|c| c.set(false));
            s
        };
        for p in [flow(0.0, 5.0, 1.0), flow(4.0, 0.0, -0.5)] {
            assert_ne!(stamp(&p, true), stamp(&p, false), "the stacked cache reads stale: {p:?}");
        }
        // The new poses: a lean alone reads stale too (the old moves).
        for p in [flow(5.0, 0.0, 0.0), flow(0.0, -3.0, 0.0)] {
            assert_ne!(stamp(&p, true), stamp(&p, false), "a lean's old poses read stale: {p:?}");
        }
        for p in [flow(0.0, 0.0, 1.0), flow(0.0, 0.0, 0.0), seed_params(OpType::Pocket.ordinal())] {
            assert_eq!(stamp(&p, true), stamp(&p, false), "keeps its stamp: {p:?}");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7342::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
