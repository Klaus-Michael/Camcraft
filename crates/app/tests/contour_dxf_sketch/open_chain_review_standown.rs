//! #5811/#7858: the app setter of the crossing-law stand-down, pinned at
//! the app level. Unset drawn centre-lines cut without a hold; a sided
//! ride and a crossing closed-ring pair never pass silently.
//! Gate map: app::operation (contour_sketch).
//! Provenance: synthetic ASCII DXF lines; the plus drawing is the issue's own (#5811).

use super::*;
use super::review_avoid::crossing_fixture;
use super::review_direction::{entity_lines, four_mm_tool, placed_world, replace_drawing};
use camcraft_app::verify::Warning;

#[test]
fn unset_crossing_centerlines_cut_both_runs_without_a_crossing_hold() {
    // #5811: the sketch route sets `open_centerline` only where every item
    // is an unsided drawn centre-line, so law (a) stands down and the plus
    // cuts without a hold. The mutation of #7858 finding 2 (the app passing
    // `false` here) would put a `Crossing` warning back into `warns` and
    // turn this test red.
    let (dir, world, mut history, _) = placed_world("review-standown-unset", &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[
        ((0.0, 0.0), (40.0, 0.0)), ((20.0, -20.0), (20.0, 20.0)),
    ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    assert_eq!(chains.len(), 2);
    let mut op = operation_for("edge", chains[0], TOOL, stock_contour_params());
    op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
        entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
    }).collect());
    let (path, warns) = operation::generate(&world, &op, "Unset crossing centerlines")
        .expect("unset crossing centre-lines must generate");
    // Not vacuous: the plus really cuts both runs, so the two Feed moves
    // cross in XY at the shared depth.
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let horizontal = feeds.iter().any(|m| m.from.y.abs() < 1e-6 && m.to.y.abs() < 1e-6
        && (m.to.x - m.from.x).abs() > 10.0);
    let vertical = feeds.iter().any(|m| (m.from.x - 20.0).abs() < 1e-6 && (m.to.x - 20.0).abs() < 1e-6
        && (m.to.y - m.from.y).abs() > 10.0);
    assert!(horizontal && vertical, "the plus must cut both runs: {feeds:?}");
    let held: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::Crossing { .. })).collect();
    assert!(held.is_empty(), "the crossing law stands down for unset centre-lines (#5811), held by {warns:?}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn sided_crossing_centerlines_refuse_at_the_wall_check() {
    // #7858 finding 1: an item with a side is an offset ride beside a wall,
    // not a drawn centre-line; the stand-down never covers it. Two Left-
    // sided crossing rides refuse at the sided wall check before verify,
    // and the refusal names both chains.
    let (dir, world, _, chains, _) = crossing_fixture("review-standown-sided");
    let entity = model::find_by_name(&world, "Cut").expect("Cut");
    let op = model::operation_of(&world, &entity).expect("operation");
    let error = operation::generate(&world, &op, "Sided crossing rides")
        .expect_err("sided crossing rides must refuse").to_string();
    assert!(error.contains("wall") && (error.contains("clear") || error.contains("enters")), "{error}");
    assert!(chains.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn crossing_closed_rings_refuse_by_name() {
    // #5811: the stand-down is for open centre-line runs only. Two closed
    // rings that cross form a region profile, not centre-lines: law (a)
    // stays in force and the pair never passes silently. The review of
    // #7858 allowed either shape - "crossing is still raised or the op is
    // refused". The observed shape is the refusal: the region builder
    // cannot read inside vs outside of a crossing ring pair, so the
    // chaining law refuses the op by name, at the crossing point, and
    // names the remedy (a per-chain side override). This test pins that
    // refusal, not the warning: the crossing is reported before verify
    // can raise it.
    let (dir, world, mut history, _) = placed_world("review-standown-rings", &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[
        ((0.0, 0.0), (20.0, 0.0)), ((20.0, 0.0), (20.0, 20.0)),
        ((20.0, 20.0), (0.0, 20.0)), ((0.0, 20.0), (0.0, 0.0)),
        ((10.0, -10.0), (30.0, -10.0)), ((30.0, -10.0), (30.0, 10.0)),
        ((30.0, 10.0), (10.0, 10.0)), ((10.0, 10.0), (10.0, -10.0)),
    ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    assert!(!chains.is_empty(), "the two rings must read as chains");
    let mut op = operation_for("edge", chains[0], TOOL, stock_contour_params());
    op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
        entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
    }).collect());
    let error = operation::generate(&world, &op, "Crossing closed rings")
        .expect_err("a crossing closed-ring pair must not pass silently")
        .to_string();
    // The refusal names the crossing and the remedy, by the chaining law.
    assert!(error.contains("crosses or touches"), "the refusal must name the crossing: {error}");
    assert!(error.contains("side override"), "the refusal must name the remedy: {error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mixed_sketch_sided_chain_keeps_the_crossing_law_at_verify() {
    // #7858 review BLOCKER (mutation M-A): the whole fix is the sided guard
    // of the sketch setter (generate.rs). A pure sided crossing sketch can
    // never reach verify: two crossing sided rides always fail the sided
    // wall check first, because each ride crosses the other chain's wall
    // polyline (the refusal test above pins that refusal). So the pin takes
    // the shape the guard actually decides: one sided chain, standing well
    // clear of the crossing unset pair. The sided item keeps
    // `open_centerline` false, law (a) stays in force, and the unset pair's
    // crossing holds the post at verify with a `Crossing` finding. Under
    // M-A (the condition becomes `true`, the behaviour of main) the
    // stand-down covers the mixed sketch, the finding disappears, and this
    // test goes red. For a sided-only sketch the guard line is defence in
    // depth: the wall check refuses the crossing rides before verify can
    // raise the finding (the review thread records this).
    let (dir, world, mut history, _) = placed_world("review-standown-mixed", &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[
        ((0.0, 0.0), (40.0, 0.0)), ((20.0, -20.0), (20.0, 20.0)),
        ((0.0, 30.0), (40.0, 30.0)),
    ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    assert_eq!(chains.len(), 3, "the three lines must read as three chains");
    // Read the three chains from their preview points: the unset pair is the
    // plus (y=0 and x=20); the sided chain stands at y=30, ten millimetres
    // clear of the plus's top end (20, 20).
    let mut horizontal = None;
    let mut vertical = None;
    let mut sided = None;
    for chain in &chains {
        let shown = operation::chains_of(&world, &operation_for("edge", *chain, TOOL, stock_contour_params()));
        let pts = &shown[0];
        if pts.iter().all(|p| p.y.abs() < 1e-6) { horizontal = Some(*chain); }
        else if pts.iter().all(|p| (p.x - 20.0).abs() < 1e-6) { vertical = Some(*chain); }
        else if pts.iter().all(|p| (p.y - 30.0).abs() < 1e-6) { sided = Some(*chain); }
    }
    let (Some(horizontal), Some(vertical), Some(sided)) = (horizontal, vertical, sided) else {
        panic!("the drawing must read as one horizontal, one vertical and one far chain: {chains:?}");
    };
    // The unset pair carries no side (Centreline); the far chain rides Left,
    // so its offset ride stands at y=32: two millimetres from its own wall
    // and clear of the plus.
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![
            ChainOverride { entity: "edge".into(), chain: horizontal, side: None, reverse: false },
            ChainOverride { entity: "edge".into(), chain: vertical, side: None, reverse: false },
            ChainOverride { entity: "edge".into(), chain: sided, side: Some(ChainSide::Left), reverse: false },
        ];
    }
    let mut op = operation_for("edge", horizontal, TOOL, params);
    op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
        entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
    }).collect());
    let (path, warns) = operation::generate(&world, &op, "Mixed sided and unset runs")
        .expect("a far sided chain must not refuse the mixed sketch");
    // Not vacuous: the unset pair really cuts through the crossing, and the
    // sided chain cuts its own ride beside its wall.
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let unset_horizontal = feeds.iter().any(|m| m.from.y.abs() < 1e-6 && m.to.y.abs() < 1e-6
        && (m.to.x - m.from.x).abs() > 10.0);
    let unset_vertical = feeds.iter().any(|m| (m.from.x - 20.0).abs() < 1e-6 && (m.to.x - 20.0).abs() < 1e-6
        && (m.to.y - m.from.y).abs() > 10.0);
    let sided_ride = feeds.iter().any(|m| (m.from.y - 32.0).abs() < 0.05 && (m.to.y - 32.0).abs() < 0.05
        && (m.to.x - m.from.x).abs() > 10.0);
    assert!(unset_horizontal && unset_vertical && sided_ride,
        "the mixed sketch must cut all three runs: {feeds:?}");
    let held: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::Crossing { .. })).collect();
    assert!(!held.is_empty(),
        "the sided chain must keep law (a) in force for the mixed sketch: {warns:?}");
    assert!(held[0].blocks_post(), "the crossing finding must hold the post: {:?}", held[0]);
    let Warning::Crossing { moves } = held[0] else { unreachable!("a Crossing is held above") };
    let (ma, mb) = (&path.moves[moves[0]], &path.moves[moves[1]]);
    assert_eq!(ma.kind, MoveKind::Feed, "the finding names a Feed");
    assert_eq!(mb.kind, MoveKind::Feed, "the finding names a Feed");
    assert!((ma.from.z - mb.from.z).abs() < 1e-9 && (ma.to.z - mb.to.z).abs() < 1e-9,
        "the finding must name the two feeds at the shared cutting depth: {ma:?} {mb:?}");
    assert!((ma.from.z - 8.0).abs() < 0.05,
        "the crossing must sit at the cutting depth (stock top 10, bottom -2): {ma:?}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}