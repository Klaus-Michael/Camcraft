//! The scoped salt of #8152: a Face reads the stock that earlier operations
//! left under its tool's swept disc, not over a box round its path, and a
//! Face of the stock reads it too. Its levels and its rapid stop come from
//! that read, so every Face cache reads Stale once. Other kinds keep their
//! stamps. Provenance: our own staleness design (`stamp`, the #3704 law).

use std::hash::Hasher;

use super::OpParams;

/// Write the #8152 salt into `h` for a Face, with or without a stepdown
/// (the rapid stop of a Face without one reads the same stock top).
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Face { .. }) {
        h.write(b"face-swept-disc-stock-8152");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn digest(p: &OpParams) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        write(p, &mut h);
        h.finish()
    }

    #[test]
    fn the_salt_moves_the_digest_of_every_face_and_of_no_other_kind() {
        let empty = std::hash::DefaultHasher::new().finish();
        for step in [None, Some(0.5)] {
            let mut p = seed_params(OpType::Face.ordinal());
            if let OpParams::Face { stepdown, .. } = &mut p {
                *stepdown = step;
            }
            assert_ne!(digest(&p), empty, "an old Face cache (stepdown {step:?}) reads stale");
        }
        for kind in [OpType::Pocket, OpType::Contour, OpType::Pocket3D] {
            assert_eq!(digest(&seed_params(kind.ordinal())), empty, "another kind keeps its stamp");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("face_sweep::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
