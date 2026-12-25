//! The scoped salt of #8367: a 2D Contour with a vertical lead-in height and
//! an Arc, Ramp or Helix level transition left a ridge under the lead-in,
//! which the next level's lead-in cut together with its full stepdown (or
//! its rapid met). A cache made before reads Stale once; a contour without
//! the height, or whose levels all dive, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether an older build could leave the ridge: a lead height, and a level
/// transition that lands on the cut plane. The parameters do not say on
/// which side each ring is cut.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, links, .. } if links.approach.lead_height > 0.0 && links.arm(*entry) != Entry3D::Plunge)
}

/// Write the #8367 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-lead-height-ridge-8367");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(from: Entry3D, transition: Option<Entry3D>, height: f64) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, links, .. } = &mut p {
            (*entry, links.transition, links.approach.lead_height) = (from, transition, height);
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_lead_height_over_a_flat_landing_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        for t in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
            assert_ne!(digest(&contour(Entry3D::Plunge, Some(t), 2.0)), empty, "{t:?}: an old path with the ridge reads stale");
            assert_eq!(digest(&contour(Entry3D::Plunge, Some(t), 0.0)), empty, "{t:?}: no height keeps its stamp");
        }
        for t in [None, Some(Entry3D::Plunge)] {
            assert_eq!(digest(&contour(Entry3D::Plunge, t, 2.0)), empty, "{t:?}: each level dives");
        }
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8367::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
