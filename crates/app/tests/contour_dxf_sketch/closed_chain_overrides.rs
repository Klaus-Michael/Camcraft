//! #6761: the per-chain overrides of a 2D Contour on picked closed sketch
//! chains. A per-chain Reverse flips that chain's cut direction (#6847,
//! moved here from the suite root). The Boundary settings read each
//! chain's own side. An Inside chain and an Outside chain
//! of one operation, with Tool containment On, both put the tool centre on
//! their drawn line. Without the per-chain side the Inside chain's ring
//! moves two tool radii into the hole.
//! Gate map: covers app::operation (contour_sketch, boundary, boundary_ctx).
//! Provenance: the suite's own plate DXF and the Boundary containment law.

use super::*;
use camcraft_app::operation::{AreaControls, Containment};
use camcraft_app::schema::Operation;

/// The R8 hole of the plate: x, y, radius.
const BIG: (f64, f64, f64) = (25.0, 55.0, 8.0);
/// The R6 hole of the plate: x, y, radius.
const SMALL: (f64, f64, f64) = (95.0, 55.0, 6.0);
/// Slack for a cut point against a drawn circle: arc fit and chord tolerance.
const TOL: f64 = 0.02;

/// The (min, max) distance from `(cx, cy)` of the ends of the arc feeds
/// around it (the ring, not the straight move in from the plunge), and
/// how many there are.
fn ring(path: &camcraft_app::cl::Toolpath, (cx, cy, _): (f64, f64, f64), slack: f64) -> (f64, f64, usize) {
    let d: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter(|m| m.arc.is_some_and(|a| (a.center.x - cx).hypot(a.center.y - cy) < slack))
        .flat_map(|m| [m.from, m.to])
        .map(|p| (p.x - cx).hypot(p.y - cy))
        .collect();
    let lo = d.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = d.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (lo, hi, d.len())
}

#[test]
fn per_chain_reverse_flips_cut_direction_of_closed_chain() {
    let (_dir, world, mut history) = sheet_world("per_chain_reverse");
    let ids = plate_ids(&world);
    let picks = vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) },
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.small_circle) },
    ];
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![
            ChainOverride {
                entity: "plate".into(),
                chain: ids.big_circle,
                side: Some(ChainSide::Outside),
                reverse: false,
            },
            ChainOverride {
                entity: "plate".into(),
                chain: ids.small_circle,
                side: Some(ChainSide::Inside),
                reverse: true,
            },
        ];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "gen");
    let op_e = model::find_by_name(&world, "Cut").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    let big_ccw = cache.path.moves.iter().find_map(|m| {
        m.arc.filter(|a| a.center.x < 40.0).map(|a| a.ccw)
    }).expect("big_circle arc");
    let small_ccw = cache.path.moves.iter().find_map(|m| {
        m.arc.filter(|a| a.center.x > 40.0).map(|a| a.ccw)
    }).expect("small_circle arc");
    assert!(!big_ccw, "Outside climb closed circle without reverse must cut CW");
    assert!(!small_ccw, "Inside climb closed circle with reverse=true must flip to CW");
}

#[test]
fn boundary_containment_reads_each_closed_chains_own_side() {
    let (_dir, world, _history) = sheet_world("chain_boundary_side");
    let ids = plate_ids(&world);
    let picks = vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) },
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.small_circle) },
    ];
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![
            ChainOverride { entity: "plate".into(), chain: ids.big_circle, side: Some(ChainSide::Inside), reverse: false },
            ChainOverride { entity: "plate".into(), chain: ids.small_circle, side: Some(ChainSide::Outside), reverse: false },
        ];
    }
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Selection(picks),
        params,
        stamp: None,
        setup: None,
        area: AreaControls { containment: Some(Containment::On), ..Default::default() },
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let (path, _) = operation::generate(&world, &op, "Cut").unwrap_or_else(|e| panic!("generate: {e}"));
    // Containment On: the tool centre rides the drawn line of each chain,
    // the Inside hole and the Outside hole alike. A law that read the
    // Inside chain as Outside would put its ring at R8 - 2 x 2 = R4.
    for (name, hole) in [("Inside R8", BIG), ("Outside R6", SMALL)] {
        let (lo, hi, n) = ring(&path, hole, TOL);
        assert!(n > 0, "{name}: no ring arc around the chain centre");
        assert!(
            (lo - hole.2).abs() < TOL && (hi - hole.2).abs() < TOL,
            "{name}: Containment On must put the tool centre on the drawn circle R{}, got R{lo:.4}..R{hi:.4}",
            hole.2
        );
    }
}
