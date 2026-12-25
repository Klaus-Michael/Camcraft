//! The scoped salt of #8137: a Trochoidal Slot whose forward step
//! leaves high cusps on the walls is refused by name now, where it was
//! posted without a word. The cusp law reads the channel width too - the
//! bore's gap to the first loop grows with it - so a wide channel is
//! refused at a short step where the old law cut, and no subset of the
//! inputs bounds the change: the salt covers the whole kind, and every
//! Trochoidal Slot saved before it reads Stale once. Every other kind
//! keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op's outcome can have changed. The whole kind (#8158
/// review BLOCKER): the law reads the step and the channel width, and
/// the width enters through the bore's gap to the first loop, so an
/// input subset of the stamp cannot bound where the outcome moves.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::TrochoidalSlot { .. })
}

/// Write the #8137 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(params) {
        h.write(b"trochoid-step-reach-8137");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_TROCHOID_STEP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_TROCHOID_STEP_SALT.with(std::cell::Cell::get)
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
            SKIP_TROCHOID_STEP_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &part, p, "Op", None).expect("digest");
            SKIP_TROCHOID_STEP_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_trochoidal_slot_cache_saved_before_8137_reads_stale_and_no_other_kind() {
        let slot = |s: f64, width: f64| {
            let mut p = seed_params(OpType::TrochoidalSlot.ordinal());
            if let OpParams::TrochoidalSlot { step, width: w, .. } = &mut p {
                *step = s;
                *w = width;
            }
            p
        };
        // The kind is covered whole (#8158 review BLOCKER): the cusp law
        // reads the channel width too - the bore's gap to the first loop
        // grows with it - so a wide channel is refused at a short step
        // where the old law cut, and such a saved cache used to stay
        // Fresh and post cusps over the limit.
        assert!(changes("EM-1000-4FL", &slot(10.0, 16.0)), "a long step: stale");
        assert!(changes("EM-1000-4FL", &slot(1.0, 16.0)), "the default step: stale, the kind is covered");
        assert!(changes("EM-1000-4FL", &slot(1.0, 140.0)), "a wide channel at a short step: stale");
        assert!(!changes("EM-1000-4FL", &seed_params(OpType::Slot.ordinal())), "another kind: kept");
    }
}
