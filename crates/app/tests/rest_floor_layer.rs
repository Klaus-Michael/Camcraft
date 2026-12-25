//! #6386 (slice 1): a floor layer that the rougher leaves on the pocket
//! floor. The entered-tool rest pass is blind to it: it trusts the
//! entered previous tool and cuts the same path with or without the
//! layer. The previous-operations rest pass reads the stock the rougher
//! leaves and cuts the layer away. A rounding-scale layer (1e-9 mm) and a
//! thin layer (0.001 mm) are inputs the two modes must handle without a
//! wrong reading. An entered tool that is not larger than the rest tool,
//! and a rougher that was never generated, are refused by name.
//!
//! Gate map (#6386): covers app::operation (rest_op), app::commands
//! (gates' rest_gate, the create door), motion::machining2d (rest2d),
//! app::stock_sim (stock_grid, Columns).
//!
//! Provenance: our own fixtures (pocket_support's block with a pocket);
//! no other CAM product's code, text or output consulted.

mod common;
mod pocket_support;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{PocketStrategy, RestParams, RestSource};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::Columns;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, recognize};
use flecs_ecs::prelude::*;
use pocket_support::{block_with_pocket, rounded_rect};

const BIG: &str = "EM-1200-2FL";
const SMALL: &str = "EM-0400-2FL";
const TOP: f64 = 20.0;
const FLOOR: f64 = 16.0;
const A: f64 = 30.0;
const B: f64 = 20.0;
const CORNER: f64 = 3.0;

fn part() -> camcraft_app::geometry::Mesh {
    block_with_pocket(40.0, 30.0, &rounded_rect(A, B, CORNER, 16), FLOOR, TOP)
}

fn pocket(stepover: f64, bottom: f64, rest: Option<RestParams>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest,
        blend_radius: None,
        links: Links::PLANAR,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: Some(Height::fixed(TOP + 2.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(bottom),
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        tilt: None,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn rough(bottom: f64) -> OpParams {
    pocket(5.0, bottom, None)
}

fn rest_op(rest: Option<RestParams>) -> OpParams {
    pocket(1.5, FLOOR, rest)
}

fn from_ops() -> RestParams {
    RestParams {
        source: RestSource::PreviousOperations,
        previous_tool_diameter: 0.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

fn entered(diameter: f64) -> RestParams {
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter: diameter,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

/// The part, its stock and both tools; R1 roughs with the 12 mm tool down
/// to `rough_bottom`. P2 is not made yet. Nothing is generated.
fn setup(rough_bottom: f64) -> (World, History, SrcRef) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part()));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 },
            Default::default(),
        )
        .expect("stock"),
    );
    for name in [BIG, SMALL] {
        let t = catalog()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t)
            .expect("catalog");
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    let p = recognize::pockets_of(&world, "part")
        .expect("recognised")
        .into_iter()
        .next()
        .expect("the pocket");
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "part".into(),
        feature: FeatureSel::Face(p.floor),
    }]);
    h.execute(
        &world,
        CreateOperation::new(&world, "R1", BIG, src.clone(), rough(rough_bottom)).expect("rough"),
    );
    (world, h, src)
}

/// The part with the rougher R1 and the rest pass P2 in the given rest
/// mode. Nothing is generated.
fn job(rough_bottom: f64, rest: RestParams) -> (World, History, SrcRef) {
    let (world, mut h, src) = setup(rough_bottom);
    h.execute(
        &world,
        CreateOperation::new(&world, "P2", SMALL, src.clone(), rest_op(Some(rest))).expect("rest"),
    );
    (world, h, src)
}

fn generate(world: &World, h: &mut History, name: &str) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
    let e = model::find_by_name(world, name).expect("op");
    let c = model::toolpath_of(world, &e).unwrap_or_else(|| panic!("{name} generated no path"));
    let bad: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(bad.is_empty(), "{name}: {bad:?}");
    c.path.clone()
}

fn refused(world: &World, name: &str) -> String {
    match GenerateOperation::new(world, name) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("{name} generated, a refusal was expected"),
    }
}

/// Signed distance into the pocket (positive inside).
fn depth_in(p: Point2) -> f64 {
    let qx = p.x.abs() - (A - CORNER);
    let qy = p.y.abs() - (B - CORNER);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    CORNER - outside - qx.max(qy).min(0.0)
}

/// The columns at least `margin` inside the pocket that stand above the floor.
fn standing(cols: &Columns<'_>, margin: f64) -> Vec<Point2> {
    let mut out = Vec::new();
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let c = cols.center(ix, iy);
            if depth_in(c) > margin && cols.top_at(ix, iy) > FLOOR + 1e-6 {
                out.push(c);
            }
        }
    }
    out
}

fn feed_len(p: &Toolpath) -> f64 {
    p.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .sum()
}

/// The columns that stand inside the pocket after the rougher moves and
/// the rest moves are eaten from the stock grid.
fn standing_after(world: &World, rough_moves: &Toolpath, rest_moves: &Toolpath) -> Vec<Point2> {
    let mut stock = camcraft_app::stock_sim::stock_grid(world, None, 2.0).expect("the stock grid");
    for m in &rough_moves.moves {
        stock.subtract(m, 6.0, 0.005);
    }
    for m in &rest_moves.moves {
        stock.subtract(m, 2.0, 0.005);
    }
    let cell = stock.cell;
    standing(&Columns::of_grid(&stock), 2.0 * cell)
}

#[test]
fn the_entered_tool_cannot_see_a_two_mm_floor_layer_and_the_previous_operations_can() {
    // A: the rougher cuts to the floor. B: it stops 2 mm above it.
    let (wa, mut ha, _) = job(FLOOR, entered(12.0));
    let (wb, mut hb, _) = job(FLOOR + 2.0, entered(12.0));
    generate(&wa, &mut ha, "R1");
    let pa = generate(&wa, &mut ha, "P2");
    let rb = generate(&wb, &mut hb, "R1");
    let pb = generate(&wb, &mut hb, "P2");
    // (1) The entered tool is blind to the layer: it cuts the same path.
    assert!(
        (feed_len(&pb) - feed_len(&pa)).abs() < 1e-9,
        "B: {:.3} mm, A: {:.3} mm",
        feed_len(&pb),
        feed_len(&pa)
    );
    assert!(
        pb.notes
            .iter()
            .any(|n| n.contains("rest machining trusts the entered previous tool (12 mm")),
        "{:?}",
        pb.notes
    );
    // (2) The layer stands after the entered-tool pass, which cut material.
    assert!(feed_len(&pb) > 0.0, "the entered-tool pass cut nothing");
    let left = standing_after(&wb, &rb, &pb);
    assert!(
        !left.is_empty(),
        "the entered-tool pass cut the 2 mm layer it cannot see"
    );
    // (3) The previous-operations pass reads the stock and cuts the layer.
    let (wc, mut hc, _) = job(FLOOR + 2.0, from_ops());
    let (wd, mut hd, _) = job(FLOOR, from_ops());
    let rc = generate(&wc, &mut hc, "R1");
    let pc = generate(&wc, &mut hc, "P2");
    generate(&wd, &mut hd, "R1");
    let pd = generate(&wd, &mut hd, "P2");
    let still = standing_after(&wc, &rc, &pc);
    assert!(still.is_empty(), "{} column(s) of the 2 mm layer stand", still.len());
    assert!(
        pc.notes
            .iter()
            .any(|n| n.contains("the whole pocket is cut")),
        "{:?}",
        pc.notes
    );
    assert!(
        !pc.notes
            .iter()
            .any(|n| n.contains("trusts the entered previous tool")),
        "{:?}",
        pc.notes
    );
    assert!(
        feed_len(&pc) > feed_len(&pd),
        "B: {:.1} mm, A: {:.1} mm",
        feed_len(&pc),
        feed_len(&pd)
    );
}

#[test]
fn a_rounding_scale_layer_is_not_real_material() {
    let (world, mut h, _) = job(FLOOR + 1e-9, from_ops());
    let r = generate(&world, &mut h, "R1");
    let p = generate(&world, &mut h, "P2");
    let still = standing_after(&world, &r, &p);
    assert!(
        still.is_empty(),
        "a 1e-9 mm layer stands: {} column(s)",
        still.len()
    );
}

#[test]
fn a_thin_layer_does_not_change_the_readings() {
    // The entered tool is blind at any layer size: the feed equals the
    // no-layer feed.
    let (wa, mut ha, _) = job(FLOOR, entered(12.0));
    generate(&wa, &mut ha, "R1");
    let pa = generate(&wa, &mut ha, "P2");
    let (wb, mut hb, _) = job(FLOOR + 0.001, entered(12.0));
    generate(&wb, &mut hb, "R1");
    let pb = generate(&wb, &mut hb, "P2");
    assert!(
        (feed_len(&pb) - feed_len(&pa)).abs() < 1e-9,
        "thin: {:.3} mm, plain: {:.3} mm",
        feed_len(&pb),
        feed_len(&pa)
    );
    // The previous-operations pass reads the stock: no column stands.
    let (wc, mut hc, _) = job(FLOOR + 0.001, from_ops());
    let r = generate(&wc, &mut hc, "R1");
    let p = generate(&wc, &mut hc, "P2");
    let still = standing_after(&wc, &r, &p);
    assert!(
        still.is_empty(),
        "{} column(s) of the 0.001 mm layer stand",
        still.len()
    );
}

#[test]
fn an_entered_tool_that_is_not_larger_is_refused_by_name() {
    let (world, _h, src) = setup(FLOOR);
    let err = match CreateOperation::new(&world, "P2", SMALL, src, rest_op(Some(entered(4.0)))) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("the equal tool was accepted"),
    };
    assert!(err.contains("previous tool is 4 mm, this tool is 4 mm"), "{err}");
}

#[test]
fn a_rougher_that_was_never_generated_is_refused_by_name() {
    let (world, _h, _) = job(18.0, from_ops());
    let why = refused(&world, "P2");
    assert!(why.contains("operation 'R1' ahead has no toolpath"), "{why}");
}