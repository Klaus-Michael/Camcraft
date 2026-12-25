//! The scoped salt of #8398: the bore side's straight Ramp chord of a 2D
//! Contour stands only where it meets no more stock than the level's own
//! step (`contour_bore_chord::chord_within_step`); elsewhere the arm
//! zig-zags along the lead-in and the ring. A cache made before can hold
//! the old straight feed across the uncut core (12.4 mm deep with a 4 mm
//! stepdown) under `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope, read from the motion code: the proof runs only in the Ramp arm
//! of `contour_bore::bore_entry`, and it can refuse only below the first
//! level (`prev_z` under clearance) on a descent that is not the path's
//! first. On the first level `prev_z` is the clearance plane, and on the
//! first engagement the material top is the chord's own top, so the
//! proof holds there. Every descent it can refuse takes the transition
//! arm, `Links::arm(entry)` (`contour::emit_band`, `contour_avoid_emit`;
//! `contour_avoid_piece` always passes the clearance plane), so that arm
//! is Ramp: a Ramp transition, or no transition under a Ramp entry. A
//! Ramp entry under another transition keeps its stamp. `bore_entry` runs
//! only on the bore side, which a 2D Contour takes where its side is
//! Inside, where Auto resolves to Inside (a model pick's fill ratio, a
//! sketch chain's nesting), or where a chain row sets Inside. A contour
//! outside that scope cannot change and keeps its stamp; so does every
//! other kind.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether this op is a 2D Contour whose path #8398 can change: its lower
/// levels enter by Ramp on a ring that can be cut on the bore side.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let ramp = links.arm(*entry) == Entry3D::Ramp;
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    ramp && bore
}

/// Write the #8398 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-bore-ramp-chord-step-8398");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8398): digest as a document saved before the salt did.
    static SKIP_CONTOUR_RAMP_CHORD_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CONTOUR_RAMP_CHORD_SALT.with(std::cell::Cell::get)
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
    use crate::operation::{ChainOverride, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    /// Every entry arm of a 2D Contour.
    const ENTRIES: [Entry3D; 4] = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc];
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

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, rows: Vec<ChainOverride>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut p else {
            unreachable!("the seed of a 2D Contour");
        };
        *side = s;
        *entry = e;
        links.transition = transition;
        *chain_overrides = rows;
        p
    }

    fn row(side: Option<ChainSide>) -> ChainOverride {
        ChainOverride { entity: "sketch".into(), chain: crate::geometry::sketch_chains::ChainId(1), side, reverse: false }
    }

    /// Do the lower levels enter by Ramp: a Ramp transition, or none under a Ramp entry?
    fn ramps(e: Entry3D, t: Option<Entry3D>) -> bool {
        t.unwrap_or(e) == Entry3D::Ramp
    }

    /// The digest of `p` now, and as a cache made before #8398 holds it.
    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_CONTOUR_RAMP_CHORD_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "C", None).expect("digest").0;
            SKIP_CONTOUR_RAMP_CHORD_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn a_bore_side_ramp_transition_reads_stale_under_every_entry() {
        let (world, _) = world();
        let mut n = 0;
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| ramps(e, t)) {
                for p in [
                    contour(Side::Inside, e, t, Vec::new()),
                    contour(Side::Auto, e, t, Vec::new()),
                    contour(Side::Outside, e, t, vec![row(Some(ChainSide::Inside))]),
                ] {
                    assert!(applies(&p), "{e:?}/{t:?}: a bore-side Ramp is in scope");
                    let (now, old) = stamps(&world, &p);
                    assert_ne!(now, old, "{e:?}/{t:?}: a bore-side Ramp cache made before must read stale");
                    n += 1;
                }
            }
        }
        // A Ramp transition under each of the 4 entries, and a Ramp entry with no transition.
        assert_eq!(n, 3 * (4 + 1), "every Ramp class is read");
    }

    #[test]
    fn a_contour_that_cannot_change_keeps_its_stamp() {
        let (world, _) = world();
        // Lower levels that do not enter by Ramp, on any side: a Ramp
        // entry under another transition is among them (its first level
        // always passes the proof).
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| !ramps(e, t)) {
                for s in [Side::Inside, Side::Auto, Side::Outside] {
                    let p = contour(s, e, t, vec![row(Some(ChainSide::Inside))]);
                    assert!(!applies(&p), "{s:?}/{e:?}/{t:?}: no Ramp transition arm, nothing to change");
                    let (now, old) = stamps(&world, &p);
                    assert_eq!(now, old, "{s:?}/{e:?}/{t:?}: keeps its stamp");
                }
            }
        }
        // A Ramp on the wall side only: Outside with no Inside chain row.
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| ramps(e, t)) {
                for rows in [Vec::new(), vec![row(Some(ChainSide::Outside))], vec![row(None)]] {
                    let p = contour(Side::Outside, e, t, rows);
                    assert!(!applies(&p), "{e:?}/{t:?}: an Outside Ramp never reaches the bore side");
                    let (now, old) = stamps(&world, &p);
                    assert_eq!(now, old, "{e:?}/{t:?}: an Outside Ramp keeps its stamp");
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
    fn a_ramp_contour_cache_saved_before_8398_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        // Side Auto: in scope (it can resolve to Inside), and it generates on the cube.
        let mut params = contour(Side::Auto, Entry3D::Ramp, None, Vec::new());
        if let OpParams::Contour { stepdown, .. } = &mut params {
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_CONTOUR_RAMP_CHORD_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_CONTOUR_RAMP_CHORD_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8398 salt must change the Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8398-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8398 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#8398 Contour cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("the regenerated Contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8398::write(params, &mut h)"), "stamp_full must call the #8398 salt");
    }
}
