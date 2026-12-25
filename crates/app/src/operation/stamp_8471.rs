//! The scoped salt of #8471: a 2D Contour with tabs and Blend turns rounds
//! its ring one time for all its levels. A cache made before can hold a tab
//! ride or a tabbed level through the stock of a corner, so it reads Stale
//! once; each other contour keeps its stamp. Provenance: our own staleness
//! design (`stamp`, the #3704 law; the #8369 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a 2D Contour with tabs and Blend turns.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { tab_count, blend_turns, .. } if *tab_count > 0 && *blend_turns)
}

/// Write the #8471 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-tab-blend-8471");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(tabs: u32, blend: bool) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, blend_turns, .. } = &mut p {
            (*tab_count, *blend_turns) = (tabs, blend);
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_tabbed_contour_with_blends_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&contour(2, true)), empty, "an old tabbed contour with blends reads stale");
        assert_eq!(digest(&contour(2, false)), empty, "a tabbed contour without blends keeps its stamp");
        assert_eq!(digest(&contour(0, true)), empty, "a contour without tabs keeps its stamp");
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8471::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
