//! Multi-chain avoidance keeps clear sided chains (#4717).
//! Gate map: app::operation (contour_sketch, avoid), app::commands.
//! Provenance: synthetic parallel DXF lines and a protected box's model faces.

use super::*;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{cube, Point3};
use super::review_direction::{entity_lines, four_mm_tool, placed_world, replace_drawing};

#[test]
fn blocked_sided_chain_is_skipped_by_name_in_both_pick_orders_and_all_blocked_refuses() {
    for reverse_order in [false, true] {
        for both_blocked in [false, true] {
            let (dir, world, mut history, _) = placed_world(
                &format!("review-avoid-{reverse_order}-{both_blocked}"), &[(0.0, 0.0), (40.0, 0.0)]);
            four_mm_tool(&world, &mut history);
            replace_drawing(&world, &entity_lines(&[
                ((0.0, 0.0), (40.0, 0.0)), ((0.0, 20.0), (40.0, 20.0)),
            ]));
            let (_, profile) = sketch::find(&world, "edge").expect("profile");
            let mut chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
            assert_eq!(chains.len(), 2);
            // Identify the blocked chain from its preview, independently of ID order.
            chains.sort_by(|a, b| {
                let y = |id| operation::chains_of(&world,
                    &operation_for("edge", id, TOOL, stock_contour_params()))[0][0].y;
                y(*a).total_cmp(&y(*b))
            });
            let blocked = chains[0];
            if reverse_order { chains.reverse(); }
            let mut params = sided_params("edge", blocked, "left", false);
            if let OpParams::Contour { chain_overrides, .. } = &mut params {
                *chain_overrides = chains.iter().map(|chain| ChainOverride {
                    entity: "edge".into(), chain: *chain, side: Some(ChainSide::Left), reverse: false,
                }).collect();
            }
            let mut op = operation_for("edge", blocked, TOOL, params);
            op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
                entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
            }).collect());
            let max_y = if both_blocked { 28.0 } else { 8.0 };
            history.execute(&world, ImportModel::from_mesh("guard", cube(
                Point3::new(-10.0, -8.0, 0.0), Point3::new(50.0, max_y, 10.0))));
            let guard = model::find_by_name(&world, "guard").expect("guard");
            op.area.do_not_touch = operation::DoNotTouch {
                clearance: 0.5,
                picks: model::features_of(&world, &guard).expect("guard faces").faces.iter()
                    .map(|face| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(face.id) }).collect(),
            };
            let result = operation::generate(&world, &op, "Mixed blocked runs");
            if both_blocked {
                let error = result.expect_err("all blocked sided chains must refuse").to_string();
                assert!(error.contains("cannot cut clear of protected 'Do not touch'")
                    && error.contains("no safe cutting room remains"), "{error}");
                assert!(chains.iter().any(|chain| error.contains(&label(&world, "edge", *chain))), "{error}");
            } else {
                let (path, _) = result.expect("one blocked chain must not discard another safe chain");
                let feeds: Vec<_> = path.moves.iter().filter(|motion| motion.kind == MoveKind::Feed).collect();
                assert!(!feeds.is_empty());
                assert!(feeds.iter().all(|motion| (motion.from.y - 22.0).abs() < 1e-6
                    && (motion.to.y - 22.0).abs() < 1e-6), "only clear ride may cut: {feeds:?}");
                assert!(path.notes.iter().any(|note| note.to_lowercase().contains("skipped")
                    && note.contains(&label(&world, "edge", blocked))), "{:?}", path.notes);
            }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn unset_empty_room_error_is_byte_identical_alone_and_with_other_unset_chains() {
    for multiple in [false, true] {
        let (dir, world, mut history, _) = placed_world(&format!("review-unset-room-{multiple}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &entity_lines(&[
            ((0.0, 0.0), (40.0, 0.0)), ((0.0, 20.0), (40.0, 20.0)),
        ]));
        let (_, profile) = sketch::find(&world, "edge").expect("profile");
        let mut chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
        chains.sort_by_key(|chain| chain.to_string());
        if !multiple { chains.truncate(1); }
        let mut op = operation_for("edge", chains[0], TOOL, stock_contour_params());
        op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
            entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
        }).collect());
        history.execute(&world, ImportModel::from_mesh("guard", cube(
            Point3::new(-10.0, -8.0, 0.0), Point3::new(50.0, 28.0, 10.0))));
        let guard = model::find_by_name(&world, "guard").expect("guard");
        let picks: Vec<_> = model::features_of(&world, &guard).expect("guard faces").faces.iter()
            .map(|face| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(face.id) }).collect();
        let names = picks.iter().map(operation::describe_sel).collect::<Vec<_>>().join(", ");
        op.area.do_not_touch = operation::DoNotTouch { clearance: 0.5, picks };
        let expected = format!("invalid machining parameters: cannot cut clear of protected 'Do not touch' {names}: no safe cutting room remains");
        let error = operation::generate(&world, &op, "Unset blocked runs")
            .expect_err("blocked unset runs retain the established refusal").to_string();
        assert_eq!(error, expected, "unset centerline error text must not acquire a side-specific chain prefix");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

pub(super) fn crossing_fixture(tag: &str) -> (PathBuf, World, History, Vec<ChainId>, ChainId) {
    let (dir, world, mut history, _) = placed_world(tag, &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[
        ((0.0, 0.0), (40.0, 0.0)), ((20.0, -20.0), (20.0, 20.0)),
    ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    assert_eq!(chains.len(), 2);
    let horizontal = *chains.iter().find(|chain| operation::chains_of(&world,
        &operation_for("edge", **chain, TOOL, stock_contour_params()))[0]
            .iter().all(|p| p.y.abs() < 1e-6)).expect("horizontal");
    let mut params = sided_params("edge", horizontal, "left", false);
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = chains.iter().map(|chain| ChainOverride { entity: "edge".into(), chain: *chain,
            side: Some(ChainSide::Left), reverse: false }).collect();
    }
    let src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
        entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
    }).collect());
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, src, params), "crossing sided paths");
    (dir, world, history, chains, horizontal)
}

fn protect_box(world: &World, history: &mut History, low: Point3, high: Point3) {
    history.execute(world, ImportModel::from_mesh("guard", cube(low, high)));
    let guard = model::find_by_name(world, "guard").expect("guard");
    let dnt = operation::DoNotTouch {
        clearance: 0.5,
        picks: model::features_of(world, &guard).expect("guard faces").faces.iter().map(|face|
            GeoSel { entity: "guard".into(), feature: FeatureSel::Face(face.id) }).collect(),
    };
    run(world, history, SetOperationDoNotTouch::new(world, "Cut", dnt), "protect the intersection");
}

#[test]
fn avoided_crossing_sided_runs_keep_clear_cutting_fragments_and_nominal_preview() {
    let (dir, world, mut history, chains, _) = crossing_fixture("review-crossing-avoid");
    protect_box(&world, &mut history, Point3::new(14.0, -6.0, 0.0), Point3::new(26.0, 6.0, 10.0));
    let entity = model::find_by_name(&world, "Cut").expect("Cut");
    let op = model::operation_of(&world, &entity).expect("operation");
    let nominal = operation::chains_of(&world, &op);
    assert_eq!(nominal.len(), 2, "preview depicts nominal rides, not an avoid-clipped approval");
    assert!(nominal.iter().all(|run| run.len() >= 2));
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate clipped crossing");
    let path = cached_path(&world, "Cut");
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
        && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter().any(|m| (m.from.y - 2.0).abs() < 0.01 && (m.to.y - 2.0).abs() < 0.01
        && (m.to.x - m.from.x).abs() > 4.0), "surviving horizontal main cut must remain");
    assert!(feeds.iter().any(|m| (m.from.x - 18.0).abs() < 0.01 && (m.to.x - 18.0).abs() < 0.01
        && (m.to.y - m.from.y).abs() > 4.0), "surviving vertical main cut must remain");
    let sim = simulate_document(&world).expect("simulate clipped crossing");
    for (x0, x1, y0, y1) in [(4.0, 8.0, 1.0, 3.0), (17.0, 19.0, 13.0, 17.0)] {
        let probe: Vec<_> = sim.surface.verts.iter().filter(|p| p.x > x0 && p.x < x1
            && p.y > y0 && p.y < y1).collect();
        assert!(!probe.is_empty());
        assert!(probe.iter().any(|p| (p.z - 8.0).abs() < 0.2), "each surviving cut must remove real stock: {probe:?}");
    }
    let mut unprotected = op;
    unprotected.area.do_not_touch = Default::default();
    let error = operation::generate(&world, &unprotected, "Intersection guard removed")
        .expect_err("without avoidance the crossing cut must refuse").to_string();
    assert!(chains.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
    assert!(error.contains("wall") && (error.contains("clear") || error.contains("enters")), "{error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn a_fully_avoided_crossing_chain_is_skipped_by_name_while_the_other_cuts() {
    let (dir, world, mut history, chains, horizontal) = crossing_fixture("review-crossing-full-skip");
    protect_box(&world, &mut history, Point3::new(-10.0, -8.0, 0.0), Point3::new(50.0, 8.0, 10.0));
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "skip fully blocked crossing chain");
    let path = cached_path(&world, "Cut");
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
        && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter().all(|m| (m.from.x - 18.0).abs() < 0.01 && (m.to.x - 18.0).abs() < 0.01),
        "only the surviving vertical run may cut: {feeds:?}");
    assert!(feeds.iter().any(|m| (m.to.y - m.from.y).abs() > 4.0));
    assert!(path.notes.iter().any(|note| note.contains("skipped blocked open sketch chain")
        && note.contains(&label(&world, "edge", horizontal))), "{:?}", path.notes);
    let other = *chains.iter().find(|chain| **chain != horizontal).expect("vertical chain");
    assert!(!path.notes.iter().any(|note| note.contains("skipped blocked open sketch chain")
        && note.contains(&label(&world, "edge", other))), "the surviving chain must not be reported skipped");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
