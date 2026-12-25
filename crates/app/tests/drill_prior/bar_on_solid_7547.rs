//! #7547: a boring bar on a hole cycle cuts at its wall and has no edge on
//! the hole's axis. A bar into solid stock is refused by name, and the
//! stock the program ahead leaves (the prior grid a later operation
//! reads) never stands lower than the tools cut: after a drill and a bar
//! it follows the cone of the drill and the floor of the bar.
//!
//! Gate map (#7547): covers camcraft_app::operation (bore_ahead: the
//! bar's law; generate). It reads camcraft_app::rest (credit: the rule
//! of main for the bar's credit; prior_plan) and does not change it.
//!
//! Provenance: our own fixtures (common::solid_part); boring practice of
//! machining handbooks (a boring bar enlarges a hole made before it); the
//! 118-degree twist drill point. The independent sweep is the closed-form
//! meridian of the two tools, written here. No vendor material.
//!
//! A submodule of the `drill_prior` suite (#3187).

use crate::common::solid_part::{cap, circle, rect, walls};
use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{Columns, Dexel};
use camcraft_app::tools::{Tool, catalog};

const DRILL: &str = "DR-0400";
const BAR: &str = "BR-1000";
const TOP: f64 = 20.0;
/// The bar's radius (BR-1000 is dia. 10) and the drill's (DR-0400).
const BAR_R: f64 = 5.0;
const DRILL_R: f64 = 2.0;

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// A 40 x 40 plate, z 0..[`TOP`]: a dia. 10 bore down to `face`, and,
/// where `floor` is below it, a dia. 4 hole from there down to `floor`.
fn plate(face: f64, floor: f64) -> Vec<Triangle> {
    let (o, wide, narrow) = (rect(-20.0, -20.0, 20.0, 20.0), circle((0.0, 0.0), BAR_R, 96), circle((0.0, 0.0), DRILL_R, 48));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    cap(&o, Some(&wide), TOP, true, &mut f);
    walls(&wide, face, TOP, false, &mut f);
    if floor < face {
        cap(&wide, Some(&narrow), face, true, &mut f);
        walls(&narrow, floor, face, false, &mut f);
        cap(&narrow, None, floor, true, &mut f);
    } else {
        cap(&wide, None, face, true, &mut f);
    }
    cap(&o, None, 0.0, false, &mut f);
    f
}

/// The plate in a solid 40 x 40 x 20 box stock, with the drill and a bar
/// of nose radius `nose` on the rack.
fn world(face: f64, floor: f64, nose: f64) -> (World, History) {
    world_in(40.0, face, floor, nose)
}

/// [`world`] in a solid box stock `side` x `side` x 20: a wide stock reads
/// the program ahead in coarse cells (#7454).
fn world_in(side: f64, face: f64, floor: f64, nose: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(plate(face, floor))));
    let stock = SetStock::new(&world, StockShape::Box { dx: side, dy: side, dz: TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, DRILL, catalog_tool(DRILL)).expect("drill"));
    let bar = Tool { nose_radius: nose, ..catalog_tool(BAR) };
    h.execute(&world, AddTool::new(&world, BAR, bar).expect("bar"));
    (world, h)
}

/// A hole cycle on the plate's axis: `radius` wide, the tool's lowest
/// point at `bottom`.
fn op(radius: f64, bottom: f64, cycle: CycleChoice) -> OpParams {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: bottom, through: false, stepped: false };
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP + 2.0),
        bottom_z: Some(Height::fixed(bottom)),
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 150.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

/// Create and generate `name`: the lowest point of its path, or the
/// refusal's text.
fn generate(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) -> Result<f64, String> {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("plate".into()), p).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, name).expect("op");
    match camcraft_app::operation::status_of(world, &e) {
        OpStatus::Ok => {
            let path = model::toolpath_of(world, &e).expect("cached path").path;
            Ok(path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min))
        }
        other => Err(format!("{other:?}: {:?}", camcraft_app::operation::failure_of(world, &e))),
    }
}

/// The stock the program leaves to an operation after all the others: the
/// prior grid of a consumer that is created and never generated. `None`
/// when nothing ahead of it has cut.
fn left(world: &World, h: &mut History) -> Option<Dexel> {
    let after = CreateOperation::new(world, "AFTER", DRILL, SrcRef::Entity("plate".into()), op(DRILL_R, 1.0, CycleChoice::Drill));
    h.execute(world, after.expect("the consumer"));
    let plan = camcraft_app::rest::prior_plan(world, "AFTER", None, DRILL_R).expect("the program ahead reads")?;
    Some(plan.simulate().expect("the prior grid"))
}

/// The grid's columns as (distance from the axis, top).
fn columns(dex: &Dexel) -> Vec<(f64, f64)> {
    let cols = Columns::of_grid(dex);
    let mut out = Vec::new();
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let c = cols.center(ix, iy);
            out.push((c.x.hypot(c.y), cols.top_at(ix, iy)));
        }
    }
    out
}

/// The lowest and highest top over the columns whose centres stand
/// `lo..hi` from the axis.
fn ring(dex: &Dexel, lo: f64, hi: f64) -> (f64, f64) {
    let tops: Vec<f64> = columns(dex).into_iter().filter(|(r, _)| (lo..hi).contains(r)).map(|(_, z)| z).collect();
    assert!(!tops.is_empty(), "no column {lo}..{hi} from the axis (cell {})", dex.cell);
    (tops.iter().copied().fold(f64::INFINITY, f64::min), tops.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// The independent sweep: the height the two tools leave at `rho` from
/// the axis, from their meridians alone. The drill (`None`: no drill
/// ran) leaves its point cone inside its radius. The bar leaves its flat
/// floor and the fillet of its nose at the wall; this sweep also grants
/// it the centre, so a credit under it is a credit under every reading
/// of the bar.
fn swept(rho: f64, drill: Option<(f64, f64)>, bar: Option<(f64, f64)>) -> f64 {
    let mut z = TOP;
    if let Some((tip, cot)) = drill.filter(|_| rho <= DRILL_R) {
        z = z.min(tip + rho * cot);
    }
    if let Some((bottom, nose)) = bar.filter(|_| rho <= BAR_R) {
        let over = (rho - (BAR_R - nose)).max(0.0);
        z = z.min(bottom + nose - (nose * nose - over * over).max(0.0).sqrt());
    }
    z
}

/// The first column whose top stands under the independent sweep: the
/// sweep's lowest point over the column's cell (and the sweep's chord
/// slack about it), less the height slack.
fn under_the_sweep(dex: &Dexel, drill: Option<(f64, f64)>, bar: Option<(f64, f64)>) -> Option<String> {
    let reach = dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2 + 0.05;
    for (rho, top) in columns(dex) {
        let lowest = (0..=16)
            .map(|k| (rho - reach + 2.0 * reach * f64::from(k) / 16.0).max(0.0))
            .map(|r| swept(r, drill, bar))
            .fold(f64::INFINITY, f64::min);
        // A column with no reading (NaN) is no proof either.
        if top.is_nan() || top < lowest - 0.02 {
            return Some(format!("the column {rho:.3} mm from the axis stands at z {top:.3}, under the z {lowest:.3} the tools cut to"));
        }
    }
    None
}

fn cot_of(drill: &Tool) -> f64 {
    1.0 / (drill.tip_angle.to_radians() * 0.5).tan()
}

#[test]
fn a_bar_into_solid_stock_is_refused_by_name_and_credits_nothing() {
    // No drill ahead: the dia. 10 bore of the plate stands solid in the
    // box stock.
    let (world, mut h) = world(8.0, 8.0, 0.4);
    let err = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 8.0, CycleChoice::Bore)).expect_err("a bar into solid stock");
    assert!(err.contains("no hole ahead of the boring bar") && err.contains("add a drilling operation"), "{err}");
    assert!(err.contains("(0.000, 0.000)") && err.contains("20.000"), "names the hole and the stock's top: {err}");
    // The operation after it reads the stock that is really there.
    assert!(left(&world, &mut h).is_none(), "a refused bar cuts nothing for the operation after it");
}

#[test]
fn a_bar_on_the_auto_cycle_into_solid_stock_is_refused_too() {
    let (world, mut h) = world(8.0, 8.0, 0.0);
    let err = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 8.0, CycleChoice::Auto)).expect_err("a bar into solid stock");
    assert!(err.contains("no hole ahead of the boring bar"), "{err}");
}

#[test]
fn a_bar_under_the_tip_of_the_drill_ahead_is_refused_by_name() {
    // The drill stops at z 12; the bar is sent to z 8, through 4 mm of
    // stock that no tool cut on the axis.
    let (world, mut h) = world(8.0, 8.0, 0.4);
    generate(&world, &mut h, "DRILL", DRILL, op(DRILL_R, 12.0, CycleChoice::Drill)).expect("the drill");
    let err = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 8.0, CycleChoice::Bore)).expect_err("a bar under the drill's tip");
    assert!(err.contains("no hole ahead of the boring bar") && err.contains("the stock the program ahead leaves stands"), "{err}");
}

#[test]
fn after_a_drill_the_credit_follows_the_drills_cone_and_the_bars_floor() {
    // The drill's tip at z 9; the bar's floor 0.6 mm over it, under the
    // drill's cone from 1 mm out. The bar's nose is 1 mm.
    let (world, mut h) = world(9.6, 9.0, 1.0);
    let tip = generate(&world, &mut h, "DRILL", DRILL, op(DRILL_R, 9.0, CycleChoice::Drill)).expect("the drill");
    let floor = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 9.6, CycleChoice::Bore)).expect("the bar in the drilled hole");
    assert!((tip - 9.0).abs() < 1e-6 && (floor - 9.6).abs() < 1e-6, "tip {tip}, floor {floor}");
    let dex = left(&world, &mut h).expect("two operations cut");
    let cell = dex.cell.abs();
    // On the axis: the cone of the drill, and no lower. No tool went
    // under the drill's tip.
    let (axis, _) = ring(&dex, 0.0, cell);
    assert!(axis >= tip - 1e-6, "the axis stands at z {axis}, under the drill's tip at z {tip}");
    assert!(axis < floor - 0.1, "the drill's cone is credited under the bar's floor: z {axis}");
    // Between the drill's wall and the bar's nose: the bar's flat floor.
    let (lo, hi) = ring(&dex, DRILL_R + cell, BAR_R - 1.0 - cell);
    assert!((lo - floor).abs() < 0.02 && (hi - floor).abs() < 0.02, "the bar's floor at z {floor}: {lo}..{hi}");
    // Outside the bar: the stock's top.
    let (out, _) = ring(&dex, BAR_R + 2.0 * cell, BAR_R + 4.0 * cell);
    assert!((out - TOP).abs() < 1e-6, "outside the bar the stock stands: {out}");
    let cot = cot_of(&catalog_tool(DRILL));
    assert_eq!(under_the_sweep(&dex, Some((tip, cot)), Some((floor, 1.0))), None);
}

/// A step of a fixed pseudo-random sequence, in 0..1.
fn next(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    ((*seed >> 33) as f64) / f64::from(1u32 << 31)
}

#[test]
fn the_credit_of_a_drill_and_a_bar_never_stands_under_an_independent_sweep() {
    let cot = cot_of(&catalog_tool(DRILL));
    let mut seed = 7547;
    let (mut generated, mut refused) = (0, 0);
    for case in 0..10 {
        // A drill to `tip` (not in each case), then a bar to `bottom`:
        // above the tip, under it, or with no drill at all.
        let drilled = case % 5 != 4;
        // The drill's flute reaches 12 mm under the stock's top.
        let tip = 8.5 + 5.5 * next(&mut seed);
        let bottom = tip - 1.5 + 5.0 * next(&mut seed);
        let nose = [0.0, 0.4, 1.0][case % 3];
        let (world, mut h) = world(bottom, if drilled { tip.min(bottom) } else { bottom }, nose);
        let ctx = format!("case {case}: drill {drilled} to z {tip:.3}, bar to z {bottom:.3}, nose {nose}");
        if drilled {
            generate(&world, &mut h, "DRILL", DRILL, op(DRILL_R, tip, CycleChoice::Drill)).unwrap_or_else(|e| panic!("{ctx}: {e}"));
        }
        let bar = generate(&world, &mut h, "BAR", BAR, op(BAR_R, bottom, CycleChoice::Bore));
        let drill = drilled.then_some((tip, cot));
        match &bar {
            Ok(_) => generated += 1,
            Err(e) => {
                assert!(e.contains("no hole ahead of the boring bar"), "{ctx}: {e}");
                refused += 1;
            }
        }
        let bar = bar.ok().map(|z| (z, nose));
        match left(&world, &mut h) {
            Some(dex) => assert_eq!(under_the_sweep(&dex, drill, bar), None, "{ctx}"),
            None => assert!(drill.is_none() && bar.is_none(), "{ctx}: a tool cut, and no grid reads it"),
        }
    }
    assert!(generated >= 2 && refused >= 2, "both branches run: {generated} generated, {refused} refused");
}

#[test]
fn a_drill_as_deep_as_the_bar_opens_its_axis_in_each_stock_size() {
    // A wide stock reads the program ahead in coarse cells: a column near
    // the axis stands on the drill's cone, over the bar's lowest point.
    // The drill ahead that reached that point opens the axis all the same
    // (#7454); 1 um short of it, it does not.
    for side in [40.0, 400.0] {
        let (world, mut h) = world_in(side, 12.0, 12.0, 0.4);
        generate(&world, &mut h, "DRILL", DRILL, op(DRILL_R, 12.0, CycleChoice::Drill)).expect("the drill");
        let bar = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 12.0, CycleChoice::Bore));
        assert!(bar.as_ref().is_ok_and(|z| (z - 12.0).abs() < 1e-6), "stock {side} mm: {bar:?}");
        let (world, mut h) = world_in(side, 12.0, 12.0, 0.4);
        generate(&world, &mut h, "DRILL", DRILL, op(DRILL_R, 12.001, CycleChoice::Drill)).expect("the short drill");
        let err = generate(&world, &mut h, "BAR", BAR, op(BAR_R, 12.0, CycleChoice::Bore)).expect_err("a bar under the drill's tip");
        assert!(err.contains("no hole ahead of the boring bar"), "stock {side} mm: {err}");
    }
}
