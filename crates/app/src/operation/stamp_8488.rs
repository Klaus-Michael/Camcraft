//! The scoped salt of #8488: the face map of a model could be the map of the
//! same triangles in another order. A path that reads the facets of a picked
//! face could then follow or protect other facets, so it reads Stale once.
//! These are the 3D Finish, the 3D Pocket and the Rotary Parallel on picked
//! faces, and each operation with a "Do not touch" face. Each other
//! operation reads no facet by its position and keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law; the #8369
//! pattern); no vendor material.

use std::hash::{DefaultHasher, Hasher};

use super::{FeatureSel, GeoSel, OpParams, SrcRef};

const SALT: &[u8] = b"facet-order-8488";

fn holds_face(picks: &[GeoSel]) -> bool {
    picks.iter().any(|g| matches!(g.feature, FeatureSel::Face(_) | FeatureSel::Patch(_)))
}

/// Write the salt where the operation cuts the facets of its picked faces.
pub(in crate::operation) fn write(src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    let by_facet = matches!(params, OpParams::Finish3D { .. } | OpParams::Pocket3D { .. } | OpParams::RotaryParallel { .. });
    if by_facet && matches!(src, SrcRef::Selection(picks) if holds_face(picks)) {
        h.write(SALT);
    }
}

/// Write the salt where "Do not touch" protects the facets of a face.
pub(in crate::operation) fn write_protected(picks: &[GeoSel], h: &mut DefaultHasher) {
    if holds_face(picks) {
        h.write(SALT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn pick(feature: FeatureSel) -> Vec<GeoSel> {
        vec![GeoSel { entity: "part".into(), feature }]
    }

    fn salted(f: impl Fn(&mut DefaultHasher)) -> bool {
        let mut h = DefaultHasher::new();
        f(&mut h);
        h.finish() != DefaultHasher::new().finish()
    }

    #[test]
    fn only_a_path_that_reads_the_facets_of_a_picked_face_takes_the_salt() {
        let on = |kind: OpType, src: SrcRef| salted(|h| write(&src, &seed_params(kind.ordinal()), h));
        for kind in [OpType::Finish3D, OpType::Pocket3D, OpType::RotaryParallel] {
            assert!(on(kind, SrcRef::Selection(pick(FeatureSel::Face(7)))), "{kind:?} on a face");
            assert!(on(kind, SrcRef::Selection(pick(FeatureSel::Patch(7)))), "{kind:?} on a surface");
            assert!(!on(kind, SrcRef::Selection(pick(FeatureSel::Chain(7)))), "{kind:?} on a chain");
            assert!(!on(kind, SrcRef::Entity("part".into())), "{kind:?} on the whole model");
        }
        assert!(!on(OpType::Contour, SrcRef::Selection(pick(FeatureSel::Face(7)))), "a 2D kind reads the outline of the face");
        assert!(salted(|h| write_protected(&pick(FeatureSel::Face(7)), h)));
        assert!(!salted(|h| write_protected(&pick(FeatureSel::Chain(7)), h)), "a protected edge holds its own points");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let read = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation").join(f)).expect(f);
        assert!(read("stamp.rs").contains("stamp_8488::write(src, params, &mut h)"));
        assert!(read("boundary_ctx.rs").contains("stamp_8488::write_protected(&a.do_not_touch.picks, &mut h)"));
    }
}
