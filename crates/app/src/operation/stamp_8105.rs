//! The scoped salt of #8105: the clip of a 3D Finish keeps the arcs that
//! cross the outline of its area, where it cut them into chords inside the
//! arc. The path moves on unchanged inputs, so a cache of a clipped 3D
//! Finish reads Stale once: one with area controls or 'Do not touch'
//! ([`write_area`], called only where the controls are not the default),
//! and one on picked faces ([`write_picks`]). A 3D Finish of a whole model
//! is not clipped and keeps its stamp, as does every other kind.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #7498
//! pattern); no vendor material.

use std::hash::{DefaultHasher, Hasher};

use super::{OpParams, SrcRef};

const SALT: &[u8] = b"finish3d-clip-keeps-arcs-8105";

/// The salt of a 3D Finish with area controls.
pub(in crate::operation) fn write_area(params: &OpParams, h: &mut DefaultHasher) {
    if matches!(params, OpParams::Finish3D { .. }) && !skip_salt() {
        h.write(SALT);
    }
}

/// The salt of a 3D Finish on picked faces.
pub(in crate::operation) fn write_picks(src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    if matches!(src, SrcRef::Selection(_)) {
        write_area(params, h);
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_CLIP_ARCS_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CLIP_ARCS_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn only_a_clipped_3d_finish_takes_the_8105_salt() {
        let salted = |f: &dyn Fn(&mut DefaultHasher)| {
            let mut h = DefaultHasher::new();
            f(&mut h);
            h.finish() != DefaultHasher::new().finish()
        };
        let (finish, pocket) = (seed_params(OpType::Finish3D.ordinal()), seed_params(OpType::Pocket3D.ordinal()));
        let (picks, model) = (SrcRef::Selection(Vec::new()), SrcRef::Entity("part".into()));
        assert!(salted(&|h| write_area(&finish, h)) && salted(&|h| write_picks(&picks, &finish, h)));
        assert!(!salted(&|h| write_picks(&model, &finish, h)), "a whole model is not clipped");
        assert!(!salted(&|h| write_area(&pocket, h)) && !salted(&|h| write_picks(&picks, &pocket, h)));
    }

    use crate::schema::Operation;
    use crate::world::World;

    /// A 3D Finish of the whole of a 60 x 40 x 10 block, and its document.
    fn finish_of_a_block() -> (World, Operation) {
        use crate::commands::{AddTool, CreateOperation, History, ImportModel};
        use crate::geometry::{Point3, cube};
        const TOOL: &str = "BN-0600";
        let world = crate::world::new_world();
        let mut history = History::default();
        history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 10.0))));
        let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog entry");
        history.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let params = seed_params(OpType::Finish3D.ordinal());
        history.execute(&world, CreateOperation::new(&world, "P", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        let e = crate::model::find_by_name(&world, "P").expect("the op");
        let op = crate::model::operation_of(&world, &e).expect("op");
        (world, op)
    }

    /// The stamp of `op`, or with `before` the one a document saved before
    /// #8105 carries.
    fn stamp(world: &World, op: &Operation, before: bool) -> u64 {
        SKIP_CLIP_ARCS_SALT.with(|c| c.set(before));
        let s = crate::operation::op_stamp(world, op, "P").expect("digest").0;
        SKIP_CLIP_ARCS_SALT.with(|c| c.set(false));
        s
    }

    /// The call of [`write_picks`] in `stamp`: a cache of a picked 3D Finish
    /// saved before #8105 reads Stale, a whole-model one keeps its stamp.
    #[test]
    fn the_call_in_stamp() {
        use crate::operation::{FeatureSel, GeoSel};
        let (world, mut op) = finish_of_a_block();
        let part = crate::model::find_by_name(&world, "part").expect("part");
        let features = crate::model::features_of(&world, &part).expect("features");
        let top = features.faces.iter().find(|f| f.normal[2] > 0.99).map(|f| f.id).expect("the top face");
        assert_eq!(stamp(&world, &op, false), stamp(&world, &op, true), "a whole model keeps its stamp");
        op.src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(top) }]);
        assert_ne!(stamp(&world, &op, false), stamp(&world, &op, true), "a picked cache from before #8105 reads Stale");
    }

    /// The call of [`write_area`] in the area stamp: a clipped cache of a
    /// whole-model 3D Finish saved before #8105 reads Stale. The source is
    /// the whole model, so [`write_picks`] adds nothing here.
    #[test]
    fn the_call_in_the_area_stamp() {
        let (world, mut op) = finish_of_a_block();
        op.area.offset = 1.0;
        op.area.outer_offset = 1.0;
        assert_ne!(stamp(&world, &op, false), stamp(&world, &op, true), "a clipped cache from before #8105 reads Stale");
    }
}
