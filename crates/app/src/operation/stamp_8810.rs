//! The scoped salt of #8810: a 2D Contour raises its level, pass and
//! bore-side stand-in traverses over carried stock (`carried_hop` in
//! `contour_step`, `contour_ring_link`, `contour_bore`, and
//! `substituted_dive_at`), and skips the straight-chord clearance exit on
//! non-Ramp-entry lower levels (`on_path_only` in `contour_bore`). A cache
//! made before can hold the old low rapid into carried stock or the old
//! stand-in dive path under `OpStatus::Ok`, so it reads `Stale` once and
//! refuses to post until regenerated.
//!
//! Scope, read from the motion code: every 2D Contour (`Side::Inside`,
//! `Side::Outside`, `Side::Auto`, and chain rows) whose `links.level` or
//! `links.pass` is `Link::Retract`, `Link::Clearance`, `Link::KeepDown`, or
//! `Link::Auto` (which resolves to `Clearance` with `stay_down_closed`).
//!
//! The second dive of a level and the stand-in of a helix that crosses an
//! earlier cut (`link_at_depth`, `helix_cross_fallback`) are shared code,
//! and they now cross over carried stock (`motion_hop`). So each other kind
//! that `generate` gives a carried top (`approach.material_top`) and that
//! runs this descent is in scope too, with each link: 2D Pocket, 2D
//! Adaptive, 2D Offset and Circular. The stamp does not know if stock is
//! carried, so each cache of these kinds reads `Stale` once.
//!
//! Every other kind keeps its stamp, because its path does not change: a
//! Slot and a Bore run the descent, but never with a carried top; a 3D
//! Pocket has a carried top, but its own descent (`machining3d::descent`).
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8368 / #8444 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// The salt of an op whose path #8810 can change, or `None`.
fn salt(params: &OpParams) -> Option<&'static [u8]> {
    match params {
        OpParams::Contour { links, .. } => {
            let in_scope = |l| matches!(l, Link::Retract | Link::Clearance | Link::KeepDown | Link::Auto);
            (in_scope(links.level) || in_scope(links.pass)).then_some(b"contour-carried-hop-and-on-path-ramp-8810".as_slice())
        }
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } | OpParams::Circular { .. } => {
            Some(b"level-dive-carried-hop-8810".as_slice())
        }
        _ => None,
    }
}

/// Write the #8810 salt into `h` for a kind in its scope.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let Some(salt) = salt(params)
        && !skip_salt()
    {
        h.write(salt);
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8810): digest as a document saved before the salt did.
    static SKIP_CONTOUR_CARRIED_HOP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CONTOUR_CARRIED_HOP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, SetStock};
    use crate::links::Links;
    use crate::machining2d::{Lead, PocketStrategy, Side};
    use crate::machining3d::Entry3D;
    use crate::operation::{ChainOverride, ChainSide, FeatureSel, GeoSel, Height, HeightReference, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    const BORE_DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nCIRCLE\n8\nbore\n10\n0\n20\n0\n40\n20\n\
         0\nENDSEC\n0\nEOF\n";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        let stock = StockShape::Box { dx: 80.0, dy: 80.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let dxf = ImportDxf::from_bytes(&world, None, "bore.dxf", BORE_DXF, &DxfOptions::default()).expect("dxf");
        h.execute(&world, dxf);
        (world, h)
    }

    fn contour(side: Side, level: Link, pass: Link) -> OpParams {
        let mut links = Links::PLANAR;
        links.level = level;
        links.pass = pass;
        links.transition = Some(Entry3D::Ramp);
        links.approach.plunge_height = 0.5;
        OpParams::Contour {
            stock_to_leave: 0.0,
            floor_stock: 0.0,
            clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
            retract_z: Height::of(HeightReference::TopOfStock, 5.0),
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(14.0),
            stepdown: 3.0,
            feed: 1200.0,
            plunge_feed: 100.0,
            climb: true,
            side,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: Entry3D::Helix,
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

    fn with_row(mut p: OpParams, side: Option<ChainSide>) -> OpParams {
        let OpParams::Contour { chain_overrides, .. } = &mut p else { unreachable!("a 2D Contour") };
        let chain = crate::geometry::sketch_chains::ChainId(1);
        chain_overrides.push(ChainOverride { entity: "sketch".into(), chain, side, reverse: false });
        p
    }

    #[test]
    fn every_contour_link_and_side_reads_stale() {
        let (world, _) = world();
        let bore = SrcRef::Entity("bore".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &bore, p, "C", None).expect("digest");
            SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(false));
            s
        };
        for side in [Side::Inside, Side::Outside, Side::Auto] {
            for link in [Link::Retract, Link::Clearance, Link::KeepDown, Link::Auto] {
                let p = contour(side, link, link);
                assert!(salt(&p).is_some(), "{side:?}/{link:?} is in scope");
                assert_ne!(stamp(&p, true), stamp(&p, false), "{side:?}/{link:?} must read stale");
            }
        }
        for row_side in [None, Some(ChainSide::Inside), Some(ChainSide::Outside)] {
            let p = with_row(contour(Side::Outside, Link::Retract, Link::Retract), row_side);
            assert!(salt(&p).is_some(), "chain row {row_side:?} is in scope");
            assert_ne!(stamp(&p, true), stamp(&p, false), "chain row {row_side:?} must read stale");
        }
    }

    /// The stamp of `kind`'s seed as a cache made before #8810 has it, and
    /// the stamp now.
    fn seed_stamps(kind: OpType) -> (u64, u64) {
        let (world, _) = world();
        let (bore, p) = (SrcRef::Entity("bore".into()), seed_params(kind.ordinal()));
        let at = |before: bool| {
            SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &bore, &p, "C", None).expect("digest").0;
            SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(false));
            s
        };
        (at(true), at(false))
    }

    #[test]
    fn a_2d_pocket_made_before_8810_reads_stale() {
        let (old, now) = seed_stamps(OpType::Pocket);
        assert_ne!(old, now, "a 2D Pocket must read stale");
    }

    #[test]
    fn a_2d_adaptive_made_before_8810_reads_stale() {
        let (old, now) = seed_stamps(OpType::Adaptive2D);
        assert_ne!(old, now, "a 2D Adaptive must read stale");
    }

    #[test]
    fn a_2d_offset_made_before_8810_reads_stale() {
        let (old, now) = seed_stamps(OpType::Offset2D);
        assert_ne!(old, now, "a 2D Offset must read stale");
    }

    #[test]
    fn a_circular_made_before_8810_reads_stale() {
        let (old, now) = seed_stamps(OpType::Circular);
        assert_ne!(old, now, "a Circular must read stale");
    }

    #[test]
    fn the_kinds_whose_path_does_not_change_keep_their_stamp() {
        for kind in [OpType::Face, OpType::Slot, OpType::Trace, OpType::Bore, OpType::Pocket3D, OpType::Drill] {
            assert!(salt(&seed_params(kind.ordinal())).is_none(), "{kind:?} is not in scope");
            let (old, now) = seed_stamps(kind);
            assert_eq!(old, now, "{kind:?} keeps its stamp");
        }
    }

    /// Save `name` with the stamp of a cache made before #8810: it loads
    /// Stale, refuses to post by name, and reads Ok after a regenerate.
    fn assert_pre_salt_cache_is_stale(world: &flecs_ecs::prelude::World, name: &str) -> flecs_ecs::prelude::World {
        let e = crate::model::find_by_name(world, name).expect("op entity");
        let op = crate::model::operation_of(world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(true));
        let old = current_stamp(world, &op.tool, &op.src, &op.params, name, op.setup.as_deref()).expect("old digest").0;
        SKIP_CONTOUR_CARRIED_HOP_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8810 salt must change the stamp of {name}");

        let path = std::env::temp_dir().join(format!("camcraft-8810-pre-salt-{name}-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on {name}");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8810 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, name).expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "saved pre-#8810 cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache must refuse to post");
        assert!(err.contains(&format!("{name}: inputs moved since generation")), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, name).expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        back
    }

    #[test]
    fn a_contour_cache_saved_before_8810_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = contour(Side::Inside, Link::Retract, Link::Retract);
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("bore".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
        let back = assert_pre_salt_cache_is_stale(&world, "C1");
        crate::posting::post_setup_unwritten(&back).expect("the regenerated Contour posts");
    }

    /// A U pocket, 40 x 30, with legs of 5 mm and 18 mm. The first row
    /// starts in the narrow leg, so its entry takes the second dive.
    const U_DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\nu\n90\n8\n70\n1\n10\n-20\n20\n15\n10\n-20\n20\n-15\n10\n-15\n20\n-15\n10\n-15\n20\n9\n\
         10\n2\n20\n9\n10\n2\n20\n-15\n10\n20\n20\n-15\n10\n20\n20\n15\n\
         0\nENDSEC\n0\nEOF\n";

    /// The stock stands at Z 32, over the Top 25 and the retract plane 27.
    #[test]
    fn a_pocket_cache_over_carried_stock_saved_before_8810_loads_stale_and_refuses_to_post() {
        const SMALL: &str = "EM-0400-2FL";
        let world = crate::world::new_world();
        let mut h = History::default();
        let stock = StockShape::Box { dx: 60.0, dy: 50.0, dz: 32.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == SMALL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, SMALL, tool).expect("tool"));
        h.execute(&world, ImportDxf::from_bytes(&world, None, "u.dxf", U_DXF, &DxfOptions::default()).expect("dxf"));
        let mut p = seed_params(OpType::Pocket.ordinal());
        let OpParams::Pocket { stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, strategy, entry, helix_radius, links, .. } = &mut p else {
            unreachable!("the seed of a 2D Pocket");
        };
        (*stepover, *stepdown, *helix_radius) = (2.0, 5.0, 1.0);
        (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(27.0)));
        (*top_z, *bottom_z) = (Height::fixed(25.0), Height::fixed(15.0));
        (*strategy, *entry) = (PocketStrategy::Zigzag, Entry3D::Helix);
        (links.level, links.pass) = (Link::Clearance, Link::Clearance);
        links.approach.plunge_height = 0.5;
        let layer = SrcRef::Selection(vec![GeoSel { entity: "u".into(), feature: FeatureSel::SketchLayer("u".into()) }]);
        h.execute(&world, CreateOperation::new(&world, "P1", SMALL, layer, p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        let notes = crate::model::toolpath_of(&world, &e).expect("cached path").path.notes.clone();
        assert!(notes.iter().any(|n| n.starts_with(crate::operation::CARRIED_STOCK_NOTE)), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("a second dive at the pass start")), "{notes:?}");
        assert_pre_salt_cache_is_stale(&world, "P1");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8810::write(params, &mut h)"), "stamp_full must call the #8810 salt");
    }
}
