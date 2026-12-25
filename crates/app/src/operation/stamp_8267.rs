//! The scoped salt of #8267: a 2D Contour whose level transition is `Arc`
//! (`transition == Some(Entry3D::Arc)` or `transition == None && entry ==
//! Entry3D::Arc`) now pre-steps unopened arc lanes in stepdown increments
//! and reuses opened bore arc radius on lower levels (`contour_entry_arc`).
//! Caches saved before this fix hold the un-stepped deeper move under
//! `OpStatus::Ok`, so they must read `Stale` once and refuse to post until
//! regenerated. Every other operation and every other 2D Contour transition
//! keeps its stamp. A second salt (#8537) covers the ones of these that can
//! cut a ring on the bore side: their lower levels now step down from the
//! opened arc.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7026 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether this op is a 2D Contour whose level transitions use `Arc`.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, links, .. } if links.arm(*entry) == Entry3D::Arc)
}

/// Whether this op can take the bore-side `Arc` level-step fix (#8537): its
/// level transition is `Arc`, and a ring can be cut on the bore side. That is
/// a side of Inside or Auto, or a chain row that sets Inside on an Outside
/// contour (the same bore side as `stamp_8368` and `stamp_8398`).
pub(super) fn applies_bore_8537(params: &OpParams) -> bool {
    let OpParams::Contour { entry, links, side, chain_overrides, .. } = params else {
        return false;
    };
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    bore && links.arm(*entry) == Entry3D::Arc
}

/// Write the #8267 and #8537 salts into `h` where [`applies`] / [`applies_bore_8537`] hold.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-arc-transition-pre-clear-8267");
    }
    if applies_bore_8537(params) && !skip_bore_8537_salt() {
        h.write(b"contour-bore-arc-level-step-8537");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8267): digest as a document saved before the salt did.
    static SKIP_CONTOUR_ARC_TRANSITION_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#8537): digest as a document saved before the #8537 salt did.
    static SKIP_CONTOUR_BORE_ARC_8537_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CONTOUR_ARC_TRANSITION_SALT.with(std::cell::Cell::get)
}

#[cfg(test)]
fn skip_bore_8537_salt() -> bool {
    SKIP_CONTOUR_BORE_ARC_8537_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(not(test))]
const fn skip_bore_8537_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::links::Links;
    use crate::machining2d::{Lead, Side};
    use crate::operation::{ChainOverride, Height,HeightReference, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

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

    fn contour(entry: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut links = Links::PLANAR;
        links.transition = transition;
        links.approach.plunge_height = 2.0;
        OpParams::Contour {
            stock_to_leave: 0.0,
            floor_stock: 0.0,
            clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
            retract_z: Height::of(HeightReference::TopOfStock, 5.0),
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(8.0),
            stepdown: 4.0,
            feed: 1200.0,
            plunge_feed: 100.0,
            climb: true,
            side: Side::Outside,
            lead: Lead::Linear { length: 5.0 },
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            links,
            chain_overrides: Vec::new(),
            picks: Default::default(),
            finish: None,
            finish_feed: None,
        }
    }

    fn row(chain: u128,side: Option<ChainSide>) -> ChainOverride {
        ChainOverride { entity: "sketch".into(), chain: crate::geometry::sketch_chains::ChainId(chain), side, reverse: false }
    }

    #[test]
    fn only_arc_transition_contours_move_their_stamp() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_CONTOUR_ARC_TRANSITION_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest");
            SKIP_CONTOUR_ARC_TRANSITION_SALT.with(|c| c.set(false));
            s
        };
        for (entry, transition) in [
            (Entry3D::Plunge, Some(Entry3D::Arc)),
            (Entry3D::Ramp, Some(Entry3D::Arc)),
            (Entry3D::Helix, Some(Entry3D::Arc)),
            (Entry3D::Arc, Some(Entry3D::Arc)),
            (Entry3D::Arc, None),
        ] {
            let p = contour(entry, transition);
            assert!(applies(&p), "{entry:?}/{transition:?} transitions by Arc");
            assert_ne!(stamp(&p, true), stamp(&p, false), "{entry:?}/{transition:?} must read stale");
        }
        for (entry, transition) in [
            (Entry3D::Plunge, None),
            (Entry3D::Ramp, None),
            (Entry3D::Arc, Some(Entry3D::Plunge)),
            (Entry3D::Arc, Some(Entry3D::Ramp)),
        ] {
            let p = contour(entry, transition);
            assert!(!applies(&p), "{entry:?}/{transition:?} does not transition by Arc");
            assert_eq!(stamp(&p, true), stamp(&p, false), "{entry:?}/{transition:?} keeps its stamp");
        }
        for kind in [OpType::Pocket, OpType::Face] {
            let p = seed_params(kind.ordinal());
            assert_eq!(stamp(&p, true), stamp(&p, false), "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_contour_cache_saved_before_8267_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = contour(Entry3D::Plunge, Some(Entry3D::Arc));
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_CONTOUR_ARC_TRANSITION_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_CONTOUR_ARC_TRANSITION_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8267 salt must change the Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8267-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8267 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "saved pre-#8267 Contour cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("regenerated Contour posts");
    }

    #[test]
    fn only_inside_or_auto_arc_contours_move_8537_stamp() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_CONTOUR_BORE_ARC_8537_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest");
            SKIP_CONTOUR_BORE_ARC_8537_SALT.with(|c| c.set(false));
            s
        };
        for side_val in [Side::Inside, Side::Auto] {
            for (entry, transition) in [(Entry3D::Arc, None), (Entry3D::Plunge, Some(Entry3D::Arc))] {
                let mut p = contour(entry, transition);
                if let OpParams::Contour { side, .. } = &mut p {
                    *side = side_val;
                }
                assert!(applies_bore_8537(&p), "{side_val:?} {entry:?}/{transition:?} applies");
                assert_ne!(stamp(&p, true), stamp(&p, false), "{side_val:?} {entry:?}/{transition:?} must read stale");
            }
        }
        // A chain row can put one ring of an Outside contour on the bore side.
        let outside = |rows: &[Option<ChainSide>], transition| {
            let mut p = contour(Entry3D::Arc, transition);
            if let OpParams::Contour { chain_overrides, .. } = &mut p {
                *chain_overrides = (1..).zip(rows).map(|(i, side)| row(i, *side)).collect();
            }
            p
        };
        for rows in [&[Some(ChainSide::Inside)][..], &[None, Some(ChainSide::Outside), Some(ChainSide::Inside)]] {
            let p = outside(rows, None);
            assert!(applies_bore_8537(&p), "Outside with the chain rows {rows:?} applies");
            assert_ne!(stamp(&p, true), stamp(&p, false), "Outside with the chain rows {rows:?} must read stale");
            let p = outside(rows, Some(Entry3D::Ramp));
            assert!(!applies_bore_8537(&p), "a Ramp transition with the chain rows {rows:?} keeps its stamp");
            assert_eq!(stamp(&p, true), stamp(&p, false));
        }
        for rows in [&[][..], &[None], &[Some(ChainSide::Outside)]] {
            let p = outside(rows, None);
            assert!(!applies_bore_8537(&p), "Outside with the chain rows {rows:?} keeps its stamp");
            assert_eq!(stamp(&p, true), stamp(&p, false));
        }
        let mut inside_plunge = contour(Entry3D::Plunge, None);
        if let OpParams::Contour { side, .. } = &mut inside_plunge {
            *side = Side::Inside;
        }
        assert!(!applies_bore_8537(&inside_plunge), "non-Arc transition keeps its stamp");
        assert_eq!(stamp(&inside_plunge, true), stamp(&inside_plunge, false));
        let pocket = seed_params(OpType::Pocket.ordinal());
        assert_eq!(stamp(&pocket, true), stamp(&pocket, false));
    }

    #[test]
    fn a_contour_cache_saved_before_8537_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = contour(Entry3D::Arc, None);
        if let OpParams::Contour { side, .. } = &mut params {
            *side = Side::Auto;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_CONTOUR_BORE_ARC_8537_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_CONTOUR_BORE_ARC_8537_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8537 salt must change the bore Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8537-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8537 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "saved pre-#8537 Contour cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("regenerated Contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8267::write(params, &mut h)"), "stamp_full must call the #8267 salt");
    }
}
