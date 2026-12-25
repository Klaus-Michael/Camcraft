//! The scoped salt of #8368: a 2D Contour no longer feeds deeper than one
//! stepdown on its lower levels. Two laws moved the path on unchanged
//! inputs: the pass link Keep down lifts where the level above did not cut
//! that way and dives at the next ring's lead-in (`contour_pass_floor::
//! cut_above`, `lifted_dive`), and a lower level's stand-in axial dive on
//! the bore side lands only in a column the level above opened
//! (`contour_pass_floor::opened_dive`). A cache made before - before or
//! after #8284 alike, with any transition - can hold the old deep feed
//! under `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope, read from the motion code: the first law runs only where the
//! pass link is Keep down; the second only on the bore side, which a 2D
//! Contour takes where its side is Inside, where Auto resolves to Inside
//! (a model pick's fill ratio, a sketch chain's nesting), or where a chain
//! row sets Inside. A contour with neither - Outside with no Inside chain
//! row, and a pass link other than Keep down - cannot change, and keeps
//! its stamp; so does every other kind.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::links::Link;
use crate::machining2d::Side;

/// Whether this op is a 2D Contour whose path #8368 can change: a Keep
/// down pass link, or a ring that can be cut on the bore side.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, links, chain_overrides, .. } = params else {
        return false;
    };
    links.pass == Link::KeepDown
        || *side != Side::Outside
        || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside))
}

/// Write the #8368 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-lower-level-depth-8368");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8368): digest as a document saved before the salt did.
    static SKIP_CONTOUR_DEPTH_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CONTOUR_DEPTH_SALT.with(std::cell::Cell::get)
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
    use crate::machining3d::Entry3D;
    use crate::operation::{ChainOverride, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    /// Every transition class a 2D Contour can take on its lower levels.
    const TRANSITIONS: [Option<Entry3D>; 5] =
        [None, Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Helix), Some(Entry3D::Plunge)];

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn contour(s: Side, pass: Link, transition: Option<Entry3D>, rows: Vec<ChainOverride>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { side, links, chain_overrides, .. } = &mut p else {
            unreachable!("the seed of a 2D Contour");
        };
        *side = s;
        links.pass = pass;
        links.transition = transition;
        *chain_overrides = rows;
        p
    }

    fn row(side: Option<ChainSide>) -> ChainOverride {
        ChainOverride { entity: "sketch".into(), chain: crate::geometry::sketch_chains::ChainId(1), side, reverse: false }
    }

    /// The digest of `p` now, and as a cache made before #8368 holds it.
    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_CONTOUR_DEPTH_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "C", None).expect("digest").0;
            SKIP_CONTOUR_DEPTH_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn a_keep_down_pass_link_reads_stale_under_every_transition() {
        let (world, _) = world();
        for t in TRANSITIONS {
            for side in [Side::Outside, Side::Inside, Side::Auto] {
                let p = contour(side, Link::KeepDown, t, Vec::new());
                assert!(applies(&p), "{side:?}/{t:?}: Keep down is in scope");
                let (now, old) = stamps(&world, &p);
                assert_ne!(now, old, "{side:?}/{t:?}: a Keep down cache made before must read stale");
            }
        }
    }

    #[test]
    fn a_bore_side_contour_reads_stale_under_every_transition_and_pass_link() {
        let (world, _) = world();
        for t in TRANSITIONS {
            for pass in [Link::Retract, Link::Clearance] {
                for p in [
                    contour(Side::Inside, pass, t, Vec::new()),
                    contour(Side::Auto, pass, t, Vec::new()),
                    contour(Side::Outside, pass, t, vec![row(Some(ChainSide::Inside))]),
                ] {
                    assert!(applies(&p), "{pass:?}/{t:?}: a ring on the bore side is in scope");
                    let (now, old) = stamps(&world, &p);
                    assert_ne!(now, old, "{pass:?}/{t:?}: a bore-side cache made before must read stale");
                }
            }
        }
    }

    #[test]
    fn an_outside_contour_without_keep_down_keeps_its_stamp() {
        let (world, _) = world();
        for t in TRANSITIONS {
            for pass in [Link::Retract, Link::Clearance] {
                for rows in [Vec::new(), vec![row(Some(ChainSide::Outside))], vec![row(None)]] {
                    let p = contour(Side::Outside, pass, t, rows);
                    assert!(!applies(&p), "{pass:?}/{t:?}: an Outside contour without Keep down cannot change");
                    let (now, old) = stamps(&world, &p);
                    assert_eq!(now, old, "{pass:?}/{t:?}: keeps its stamp");
                }
            }
        }
        for kind in [OpType::Pocket, OpType::Face] {
            let p = seed_params(kind.ordinal());
            assert!(!applies(&p), "{kind:?} is not a 2D Contour");
            let (now, old) = stamps(&world, &p);
            assert_eq!(now, old, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_keep_down_contour_cache_saved_before_8368_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = contour(Side::Outside, Link::KeepDown, Some(Entry3D::Arc), Vec::new());
        if let OpParams::Contour { stepdown, .. } = &mut params {
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_CONTOUR_DEPTH_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_CONTOUR_DEPTH_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8368 salt must change the Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8368-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8368 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#8368 Contour cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("the regenerated Contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8368::write(params, &mut h)"), "stamp_full must call the #8368 salt");
    }
}
