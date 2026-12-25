//! The scoped salt of #8795: a 2D Contour that stays down between its levels
//! by an arc fed back to the start of that arc through stock that no level
//! above cut, up to the whole height of the stock. A cache made before reads
//! Stale once; a contour with another transition, or with a lift between its
//! levels, keeps its stamp. Provenance: our own staleness design (`stamp`,
//! the #3704 law); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;
use camcraft_motion::entry::Entry3D;

/// Whether an older build could go down by a stay-down arc: the arc as the
/// transition, and a level link that stays down (Auto where it can, or Keep
/// down). The parameters do not say where the arc's chord runs.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { links, entry, .. } = params else {
        return false;
    };
    links.arm(*entry) == Entry3D::Arc && (links.level == Link::KeepDown || super::stamp_6548::applies(params))
}

/// Write the #8795 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-arc-chord-8795");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(level: Link, arm: Entry3D) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { links, .. } = &mut p {
            (links.level, links.transition) = (level, Some(arm));
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_contour_with_a_stay_down_arc_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        for level in [Link::Auto, Link::KeepDown] {
            assert_ne!(digest(&contour(level, Entry3D::Arc)), empty, "{level:?}: an old path with the deep feed reads stale");
            for arm in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
                assert_eq!(digest(&contour(level, arm)), empty, "{level:?}, {arm:?}: no arc keeps its stamp");
            }
        }
        for level in [Link::Clearance, Link::Retract] {
            assert_eq!(digest(&contour(level, Entry3D::Arc)), empty, "{level:?} lifts between the levels");
        }
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn an_arc_entry_with_no_stated_transition_is_a_stay_down_arc_too() {
        let mut p = contour(Link::KeepDown, Entry3D::Arc);
        if let OpParams::Contour { links, entry, .. } = &mut p {
            (links.transition, *entry) = (None, Entry3D::Arc);
        }
        assert!(applies(&p), "the transition follows the entry");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8795::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
