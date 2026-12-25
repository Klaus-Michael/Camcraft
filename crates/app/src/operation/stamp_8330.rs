//! The scoped salt of #8330: a 2D Contour with Blend turns that stays down
//! between its levels ramps along the rounded ring, where an older build
//! ramped along the sharp ring and cut the inside corners almost two
//! stepdowns deep. A cache made before reads Stale once; a contour without
//! Blend turns, or with a lift between its levels, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// Whether an older build could ramp this op along the sharp ring: Blend
/// turns on, and a level link that stays down (Auto where it can, or Keep
/// down). The parameters do not say if the ring has an inside corner.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { links, blend_turns, .. } = params else {
        return false;
    };
    *blend_turns && (links.level == Link::KeepDown || super::stamp_6548::applies(params))
}

/// Write the #8330 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-blend-ramp-8330");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(level: Link, blend: bool) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { links, blend_turns, .. } = &mut p {
            (links.level, *blend_turns) = (level, blend);
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_kept_down_contour_with_blend_turns_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        for level in [Link::Auto, Link::KeepDown] {
            assert_ne!(digest(&contour(level, true)), empty, "{level:?}: an old path with the deep ramp reads stale");
            assert_eq!(digest(&contour(level, false)), empty, "{level:?}: no Blend turns keeps its stamp");
        }
        for level in [Link::Clearance, Link::Retract] {
            assert_eq!(digest(&contour(level, true)), empty, "{level:?} lifts between the levels");
        }
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8330::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
