//! The scoped salt of #7122: the rest leg of a 3D Pocket with `rest_rough`
//! refuses a restart or a keep-down link that crosses its coarse leg
//! (`machining3d::coarse_cross`), so its path can move on unchanged inputs.
//! A cache made before can hold the old path under `OpStatus::Ok`, so it
//! reads Stale once. Only a 3D Pocket with `rest_rough` runs a rest leg:
//! one without it, and every other kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7498 / #8368 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op runs a rest leg after a coarse leg of its own.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket3D { rest_rough: true, .. })
}

/// Write the #7122 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"rest-leg-reads-coarse-leg-7122");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#7122): digest as a document saved before the salt did.
    static SKIP_COARSE_LEG_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_COARSE_LEG_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;

    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
        let stock = StockShape::Box { dx: 50.0, dy: 50.0, dz: 12.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    /// The seed of a 3D Pocket over the part, with or without its rest leg.
    fn pocket(rest: bool) -> OpParams {
        let mut p = seed_params(OpType::Pocket3D.ordinal());
        let OpParams::Pocket3D { rest_rough, top_z, bottom_z, clearance_z, stepdown, .. } = &mut p else {
            unreachable!("the seed of a 3D Pocket");
        };
        *rest_rough = rest;
        *top_z = Height::fixed(12.0);
        *bottom_z = Height::fixed(2.0);
        *clearance_z = Height::fixed(25.0);
        *stepdown = 5.0;
        p
    }

    /// The digest of `p` now, and as a cache made before #7122 holds it.
    fn stamps(world: &flecs_ecs::prelude::World, name: &str, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_COARSE_LEG_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, name, None).expect("digest").0;
            SKIP_COARSE_LEG_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_a_3d_pocket_with_a_rest_leg_reads_stale() {
        let (world, _) = world();
        let (now, old) = stamps(&world, "Op", &pocket(true));
        assert_ne!(now, old, "a rest-rough 3D Pocket cache made before must read stale");
        let (now, old) = stamps(&world, "Op", &pocket(false));
        assert_eq!(now, old, "a 3D Pocket without a rest leg keeps its stamp");
        for kind in [OpType::Pocket, OpType::Contour, OpType::MultiAxisRough, OpType::RotaryOffset] {
            let p = seed_params(kind.ordinal());
            assert!(!applies(&p), "{kind:?} runs no rest leg");
            let (now, old) = stamps(&world, "Op", &p);
            assert_eq!(now, old, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_rest_rough_cache_saved_before_7122_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        h.execute(&world, CreateOperation::new(&world, "P1", TOOL, SrcRef::Entity("part".into()), pocket(true)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh cache");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let (now, old) = stamps(&world, "P1", &op.params);
        assert_eq!(op.stamp.expect("generated stamp").0, now, "the stamp of the cache");
        assert_ne!(now, old, "the #7122 salt must change the stamp");

        let path = std::env::temp_dir().join(format!("camcraft-7122-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on P1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#7122 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#7122 cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache must refuse to post");
        assert!(err.contains("P1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "P1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
    }
}
