//! The scoped salt of #7346: a 2D Contour beside a wall (Outside or Auto)
//! reads the stock over the whole travel of its plan for its entry and its
//! first level, not only over the band of one tool diameter. The travel
//! leaves that band only by a lead, a radial stock to leave or finish
//! passes: those caches read Stale once. Every other op keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::{Lead, Side};

/// Whether this op is a 2D Contour beside a wall whose travel can leave
/// the band: a lead, a radial stock to leave or finish passes.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Contour { side, lead, stock_to_leave, finish, .. }
            if *side != Side::Inside && (*lead != Lead::None || *stock_to_leave > 0.0 || finish.is_some())
    )
}

/// Write the #7346 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-travel-reach-7346");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(s: Side, l: Lead, leave: f64) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, lead, stock_to_leave, finish, .. } = &mut p {
            (*side, *lead, *stock_to_leave, *finish) = (s, l, leave, None);
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_contour_whose_travel_leaves_the_band_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        let lead = Lead::Linear { length: 5.0 };
        assert_ne!(digest(&contour(Side::Outside, lead, 0.0)), empty, "an old Outside contour with a lead reads stale");
        assert_ne!(digest(&contour(Side::Auto, Lead::None, 0.5)), empty, "an old Auto contour with stock to leave reads stale");
        assert_eq!(digest(&contour(Side::Outside, Lead::None, 0.0)), empty, "a contour on the band keeps its stamp");
        assert_eq!(digest(&contour(Side::Inside, lead, 0.5)), empty, "an Inside contour keeps its stamp");
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7346::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
