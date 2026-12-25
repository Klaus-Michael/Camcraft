//! Always-on unit and integration tests for thin-wall / thin-island adaptive
//! roughing: cantilever stiffness policy, WallMap & localized peninsula
//! detection, 2D production PassStart::Auto wiring, named decline notes,
//! held-out shapes (peninsula, diagonal rib, conventional milling, D4, Plunge),
//! part-mask gouge guard, large-faceted-slice pre-screen work-count bound, and 3D
//! thin-rib vs thick-block control. Synthetic geometry only; no customer data.

use crate::cl::MoveKind;
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::links::Links;
use crate::load::DEFAULT_OPTIMAL_LOAD;
use crate::machining2d::arcs::ARC_FIT_TOL;
use crate::machining2d::corner_relief::CornerRelief;
use crate::machining2d::pass_start::{PassStart, StartSide};
use crate::machining2d::pocket::PocketStrategy;
use crate::machining2d::pocket_hsm::{HOP_BUDGET, PLAN_TOL, adaptive_passes_with_feeds, rings_fallbacks};
use crate::machining2d::pocket_hsm_start::adaptive_passes_from_with_feeds;
use crate::machining2d::pocket_started_on;

use super::super::raster::Raster;
use super::super::{AdaptiveSpec, BITE_LOAD, first_crossing, lift};
use super::prescreen::{MAX_PART_VERTS, points_read};
use super::probe_tests::{SynthFixture, all_11_fixtures, assert_zero_part_gouge, disc, rect, rotated_rect};
use super::{
    ThinOutcome, ThinWallPolicy, WallMap, audit_passes, detect_thin_features, plan_thin_aware, section_feed_scale,
    support_cap,
};

#[test]
fn cantilever_compliance_matches_order_study_five_specimens() {
    let expected: [(f64, f64, f64, f64); 5] = [
        (8.0, 1.0, 30.0, 0.35189),
        (10.0, 1.5, 45.0, 0.13576),
        (7.0, 2.0, 35.0, 0.02526),
        (9.0, 3.0, 50.0, 0.01113),
        (8.0, 5.0, 25.0, 0.00338),
    ];
    for (h, t, l, want) in expected {
        let got = ThinWallPolicy::cantilever_compliance_um_per_n(h, t, l, 194.0);
        assert!((got - want).abs() < 1e-4, "H={h} t={t} L={l}: got {got:.5}, want {want:.5}");
    }
    let full = ThinWallPolicy::cantilever_compliance_um_per_n(10.0, 1.5, 45.0, 194.0);
    let half = ThinWallPolicy::cantilever_compliance_um_per_n(5.0, 1.5, 45.0, 194.0);
    assert!((full / half - 8.0).abs() < 1e-9);

    let pol = ThinWallPolicy::default().with_stiffness(194.0, 100.0, 0.01);
    let band1 = pol.recommended_band_height_mm(8.0, 1.0, 30.0);
    assert!(band1.is_some_and(|b| b > 4.5 && b < 5.5), "band1={band1:?}");
    assert!(pol.recommended_band_height_mm(8.0, 5.0, 25.0).is_none());

    let g = ThinWallPolicy::default();
    assert!((g.geometric_threshold(17.0, 6.0) - 1.5).abs() < 1e-9);
    assert!((g.geometric_threshold(10.0, 6.0) - 1.0).abs() < 1e-9);
    assert!((section_feed_scale(20.0, 10.0, 0.4) - 0.5).abs() < 1e-9);
    assert!((section_feed_scale(5.0, 10.0, 0.4) - 1.0).abs() < 1e-9);
}

#[test]
fn wall_map_and_localized_peninsula_detection() {
    let stock = rect(0.0, 0.0, 30.0, 20.0);
    let thick_wall = rect(25.0, 0.0, 30.0, 20.0);
    let mat = stock.difference(&thick_wall).expect("mat");
    let mut ras0 = Raster::from_region(&mat, 0.2, 4.0).expect("ras0");
    let air = rect(-8.0, -8.0, 38.0, 28.0).difference(&stock).expect("air");
    ras0.open_air(&air);
    let pol = ThinWallPolicy::default();

    let even_passes: Vec<Vec<Point2>> = (0..12)
        .map(|k| {
            let x = -2.0 + k as f64 * 2.0;
            vec![Point2::new(x, -2.0), Point2::new(x, 22.0)]
        })
        .collect();
    let a = audit_passes(&ras0, &even_passes, 3.0, 17.0, pol, &[]);
    assert_eq!((a.sliver_events, a.singularity_events), (0, 0), "{a:?}");

    let wrap_passes = vec![
        vec![Point2::new(2.0, 2.0), Point2::new(22.0, 2.0)],
        vec![Point2::new(22.0, 2.0), Point2::new(22.0, 18.0)],
        vec![Point2::new(22.0, 18.0), Point2::new(2.0, 18.0)],
        vec![Point2::new(2.0, 18.0), Point2::new(2.0, 2.0)],
        vec![Point2::new(7.0, 7.0), Point2::new(17.0, 7.0), Point2::new(17.0, 13.0), Point2::new(7.0, 13.0), Point2::new(7.0, 7.0)],
        vec![Point2::new(10.0, 10.0), Point2::new(14.0, 10.0)],
    ];
    let b = audit_passes(&ras0, &wrap_passes, 3.0, 17.0, pol, &[]);
    assert!(b.singularity_events > 0 || b.sliver_events > 0, "expected peel/singularity: {b:?}");

    // Attached thin peninsula (1.2 mm tab on 20 x 20 thick block) must localize
    // its bounds around the protruding tab, not the full thick body.
    let body_with_tab = rect(0.0, 0.0, 20.0, 20.0).union(&rect(20.0, 9.4, 30.0, 10.6)).expect("tab");
    let tab_feats = detect_thin_features(&body_with_tab, 15.0, 6.0, 0.2, &pol).expect("tab detect");
    assert_eq!(tab_feats.len(), 1, "expected 1 localized peninsula feature");
    assert!(tab_feats[0].thickness_mm <= 1.6, "tab thickness={}", tab_feats[0].thickness_mm);
    assert!(tab_feats[0].bounds.0.x > 16.0, "peninsula bounds should localize to tab, got {:?}", tab_feats[0].bounds);

    let cap = support_cap(&stock, &thick_wall, Point2::new(23.5, 10.0), 3.0, 0.05).expect("cap");
    assert!(cap.is_some_and(|c| c.attachment_mm >= 5.4), "straight wall must support a R3 half-moon cap");

    let wm = WallMap::from_raster(&ras0, 17.0, 6.0, pol);
    let mut r_film = ras0.clone();
    for x in 0..22 {
        r_film.cut(Point2::new(x as f64, -2.0), Point2::new(x as f64, 22.0), 3.0);
    }
    let (_, pieces) = wm.describe_raster(&r_film);
    assert!(pieces.iter().all(|p| p.backed || !p.thin), "backed film must not be flagged unsupported: {pieces:?}");
}

#[test]
fn thin_rib_and_narrow_island_rough_zero_peels_and_zero_gouge() {
    let fixtures = all_11_fixtures();
    for name in ["thin-rib", "narrow-island"] {
        let fx = fixtures.iter().find(|f| f.name == name).expect("fixture");
        let center = fx.center();
        let params = fx.params();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).expect("feats");
        let ((passes, notes, strat, room, joins), feed_scales) =
            adaptive_passes_with_feeds(&center, &params, fx.name, false, Some(&fx.stock), Some(fx.height_mm)).expect("plan");
        assert_eq!(strat, PocketStrategy::Adaptive, "{name}: fell back: {notes:?}");
        assert_eq!(rings_fallbacks(&notes), 0, "{name}: unexpected rings fallback: {notes:?}");
        assert!(room.is_some(), "{name}: EntryRoom must not be dropped when thin-wall succeeds");
        assert!(first_crossing(&passes).is_none(), "{name}: passes self-cross");
        assert_eq!(feed_scales.len(), passes.len(), "{name}: feed_scales len mismatch");
        assert!(feed_scales.iter().all(|&s| (0.5..=1.0).contains(&s)), "{name}: out-of-range feed_scales");
        if name == "thin-rib" {
            assert!(feed_scales.iter().any(|&s| s < 0.95), "{name}: expected reduced feed near thin wall: {feed_scales:?}");
        }
        let r = 0.5 * fx.tool_diameter;
        assert_zero_part_gouge(name, &fx.protected(), &passes, r, 0.02);
        let rim = crate::quality::rim_for(fx.tool_diameter, ras0.h);
        let bite = crate::load::deg_at_rim(BITE_LOAD, fx.tool_diameter, rim);
        let travel = lift::travel(&ras0, &passes, &joins, (r, rim, r / 10.0, bite));
        assert!(travel.hops <= HOP_BUDGET, "{name}: hops={}", travel.hops);
        let audit = audit_passes(&ras0, &passes, r, fx.height_mm, fx.policy, &feats);
        assert_eq!(audit.peel_events, 0, "{name}: peel audit failed: {audit:?}");
        assert!(audit.max_side_imbalance_mm <= 1.5, "{name}: imbalance={:.2}", audit.max_side_imbalance_mm);
    }
}

#[test]
fn production_2d_auto_engages_thin_wall_and_stiffness_and_prescreens_fast() {
    let fx = all_11_fixtures().into_iter().find(|f| f.name == "thin-rib").expect("thin-rib");
    let region = fx.target_region();
    let center = fx.center();
    let params = fx.params();
    let side = StartSide { start: PassStart::Auto, stock: Some(fx.stock.clone()), around_part: true };

    // 2D PassStart::Auto path must engage thin-wall awareness when stock is supplied.
    let ((passes, notes, strat, room, _joins), feed_scales) =
        adaptive_passes_from_with_feeds(&region, &center, &params, "2d thin-rib", &side).expect("2d auto");
    assert_eq!(strat, PocketStrategy::Adaptive, "2D Auto fell back: {notes:?}");
    assert!(room.is_some(), "2D Auto thin-wall must preserve EntryRoom");
    assert!(notes.iter().any(|n| n.contains("thin-wall aware plan")), "expected thin-wall note: {notes:?}");
    assert!(feed_scales.iter().any(|&s| s < 0.95), "expected 2D Auto feed scaling: {feed_scales:?}");
    assert_zero_part_gouge("2d-auto-thin-rib", &fx.protected(), &passes, 0.5 * fx.tool_diameter, 0.02);

    // Full 2D pocket_started_on under PassStart::Auto must post scaled feed and 0 crossings.
    let tp = pocket_started_on(&region, &params, &[], &CornerRelief::default(), &side).expect("pocket_started_on");
    assert!(crate::verify::crossed_pairs(&tp, ARC_FIT_TOL).is_empty(), "2D Auto path crossed itself");
    let min_feed = tp
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| m.feed)
        .fold(f64::INFINITY, f64::min);
    assert!(min_feed < params.feed - 1.0, "2D Auto should modulate feed below {:.1}, got {min_feed:.1}", params.feed);

    // Stiffness policy produces a live cantilever height-band advisory note.
    let r = 0.5 * fx.tool_diameter;
    let spec = AdaptiveSpec { r, load: fx.load, tol: PLAN_TOL, climb: true, seed: Point2::new(0.0, 0.0), start: Point2::new(0.0, 0.0), bore: 0.0, helix_r: 0.0, smooth: 0.5 * r };
    let stiff = ThinWallPolicy::default().with_stiffness(194.0, 100.0, 0.015);
    let planned = match plan_thin_aware(&center, &fx.stock, &spec, fx.height_mm, stiff).expect("stiff plan") {
        ThinOutcome::Planned(p) => p,
        other => panic!("expected Planned with stiffness policy, got {other:?}"),
    };
    assert!(planned.recommended_band_mm.is_some(), "expected cantilever height band advisory");
    assert!(planned.plan.notes.iter().any(|n| n.contains("cantilever stiffness recommends Z band height")));

    // Large heavily-faceted slice (> 1,200 part vertices) declines at the vertex-budget
    // gate with a named note. The work of the pre-screen is bounded by the points that its
    // polygon calls read, not by the clock (#8868): a call in `prescreen` that runs again, or
    // a new call there, adds to the count. Work that is not a polygon call is not in it.
    let big_part = disc(25.0, 25.0, 8.0, 1_500);
    let big_stock = rect(0.0, 0.0, 50.0, 50.0);
    let big_center = big_stock.offset(5.0).expect("b1").difference(&big_part).expect("b2").offset(-r).expect("b3");
    let read_before = points_read();
    let outcome = plan_thin_aware(&big_center, &big_stock, &spec, 17.0, ThinWallPolicy::default()).expect("prescreen");
    let read = points_read() - read_before;
    let ThinOutcome::Declined(note) = &outcome else {
        panic!("expected Declined for 1500-vertex slice, got {outcome:?}");
    };
    assert!(
        note.contains("vertex budget") && note.contains(&format!("limit {MAX_PART_VERTS}")),
        "the pre-screen must decline at the vertex-budget gate, got: {note}"
    );
    // The limit is the measured count of this slice (docs/decisions/8868-prescreen-work-count.md).
    const MAX_POINTS_READ: usize = 12_468;
    assert!(read > 0, "the count must see the polygon calls of the pre-screen");
    assert!(read <= MAX_POINTS_READ, "the pre-screen read more points than its fixed limit ({read} > {MAX_POINTS_READ})");
    let ((_, decline_notes, _, _, _), _) =
        adaptive_passes_with_feeds(&big_center, &params, "faceted", false, Some(&big_stock), Some(17.0)).expect("fallback");
    assert!(
        decline_notes.iter().any(|n| n.contains("adaptive: thin-wall plan declined (")),
        "expected named decline note, got {decline_notes:?}"
    );
}

#[test]
fn held_out_peninsula_and_diagonal_conventional_d4_plunge_zero_peels() {
    // 1. Held-out attached thin peninsula (1.2 mm tab protruding 10 mm from a 14x14 body).
    let pen = SynthFixture {
        name: "heldout-peninsula",
        part: rect(6.0, 8.0, 20.0, 22.0).union(&rect(20.0, 14.4, 30.0, 15.6)).expect("pen"),
        stock: rect(0.0, 0.0, 36.0, 30.0),
        tool_diameter: 6.0,
        stock_to_leave: 0.2,
        height_mm: 15.0,
        load: DEFAULT_OPTIMAL_LOAD,
        policy: ThinWallPolicy::default(),
    };
    // 2. Held-out 45-degree rotated diagonal thin rib, D=4 mm, climb=false, Plunge entry.
    let diag = SynthFixture {
        name: "heldout-diag-conv-d4",
        part: rotated_rect(18.0, 18.0, 1.2, 18.0, 45.0),
        stock: rect(2.0, 2.0, 34.0, 34.0),
        tool_diameter: 4.0,
        stock_to_leave: 0.2,
        height_mm: 14.0,
        load: DEFAULT_OPTIMAL_LOAD,
        policy: ThinWallPolicy::default(),
    };
    for (fx, climb, entry) in [(pen, true, Entry3D::Helix), (diag, false, Entry3D::Plunge)] {
        let mut params = fx.params();
        params.climb = climb;
        params.entry = entry;
        let center = fx.center();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).expect("feats");
        assert!(!feats.is_empty(), "{}: expected detected thin feature", fx.name);
        let ((passes, notes, strat, _room, _joins), _) =
            adaptive_passes_with_feeds(&center, &params, fx.name, false, Some(&fx.stock), Some(fx.height_mm)).expect("plan");
        assert_eq!(strat, PocketStrategy::Adaptive, "{}: fell back: {notes:?}", fx.name);
        assert!(first_crossing(&passes).is_none(), "{}: passes self-cross", fx.name);
        assert_zero_part_gouge(fx.name, &fx.protected(), &passes, 0.5 * fx.tool_diameter, 0.02);
        let audit = audit_passes(&ras0, &passes, 0.5 * fx.tool_diameter, fx.height_mm, fx.policy, &feats);
        assert_eq!(audit.peel_events, 0, "{}: peel audit failed: {audit:?}", fx.name);
    }
}

fn box_tris(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    let p = Point3::new;
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut out = Vec::with_capacity(12);
    out.extend(quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)));
    out.extend(quad(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)));
    out.extend(quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)));
    out.extend(quad(p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)));
    out.extend(quad(p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)));
    out.extend(quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)));
    out
}

#[test]
fn pocket3d_open_thin_rib_scales_feed_while_thick_block_stays_nominal() {
    let stock = rect(-4.0, -4.0, 34.0, 28.0);
    let footprint = stock.offset(crate::machining3d::stock_band(3.0, true)).expect("foot");
    let p = crate::machining3d::Pocket3DParams {
        tool_diameter: 6.0,
        stepover: 6.0 * DEFAULT_OPTIMAL_LOAD,
        stepdown: 8.25,
        stock_to_leave: 0.2,
        clearance_z: 27.0,
        retract_z: Some(22.0),
        top_z: 17.0,
        bottom_z: 0.5,
        feed: 450.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        links: Links::ROUGH3D,
        pass_start: PassStart::Auto,
    };
    let open_stock = crate::machining3d::OpenStock { band: &stock, clear: Some(&stock) };
    let run_3d = |x0: f64, x1: f64| {
        let mut facets = box_tris(-4.0, -4.0, -4.0, 34.0, 28.0, 0.0);
        facets.extend(box_tris(x0, 1.0, 0.0, x1, 23.0, 17.0));
        crate::machining3d::pocket3d_open_prev(&facets, &footprint, Some(open_stock), &p, None).expect("3d")
    };
    let thin_path = run_3d(14.5, 15.5);
    assert_eq!(rings_fallbacks(&thin_path.notes), 0, "thin rib fallback: {:?}", thin_path.notes);
    assert!(crate::verify::crossed_pairs(&thin_path, ARC_FIT_TOL).is_empty(), "thin rib crossed");
    let thin_min = thin_path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| m.feed).fold(f64::INFINITY, f64::min);
    assert!(thin_min < p.feed - 1.0, "thin rib expected scaled feed < {:.1}, got {thin_min:.1}", p.feed);

    let thick_path = {
        let mut facets = box_tris(-4.0, -4.0, -4.0, 34.0, 28.0, 0.0);
        facets.extend(box_tris(20.0, -4.0, 0.0, 34.0, 28.0, 17.0));
        crate::machining3d::pocket3d_open_prev(&facets, &footprint, Some(open_stock), &p, None).expect("3d thick")
    };
    assert_eq!(rings_fallbacks(&thick_path.notes), 0, "thick control fallback: {:?}", thick_path.notes);
    assert!(crate::verify::crossed_pairs(&thick_path, ARC_FIT_TOL).is_empty(), "thick control crossed");
    let thick_min = thick_path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| m.feed).fold(f64::INFINITY, f64::min);
    assert!(thick_min >= p.feed - 1e-6, "thick control must keep nominal feed {:.1}, got {thick_min:.1}", p.feed);
}
