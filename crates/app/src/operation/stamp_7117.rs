//! The scoped salt of #7117: a tabbed 2D Contour rides over each tab between
//! two cuts of a tabbed level at the tab top, where it used to lift to the
//! retract plane, re-enter on a new lead-in and peck down. A cache made
//! before reads Stale once; a contour without tabs keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a 2D Contour with tabs.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0)
}

/// Write the #7117 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-tab-ride-7117");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(tabs: u32) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = tabs;
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_tabbed_contour_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&contour(2)), empty, "an old tabbed contour reads stale");
        assert_eq!(digest(&contour(0)), empty, "a contour without tabs keeps its stamp");
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7117::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
