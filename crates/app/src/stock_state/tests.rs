//! Provenance: generated paths and stock fixtures from the issue #6555 design notes.

mod identity;
mod parity;
mod publication;
mod read_cost;
mod rest_sources;

use crate::cl::{Move, MoveKind, Toolpath as ClPath};
use crate::commands::{History, SetStock};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::model;
use crate::operation::{Height, OpParams, SrcRef};
use crate::rest::{self, atoms, chain_of, nose_tips, simulate_ahead};
use crate::schema::{Operation, OperationMeta, ToolDef, Toolpath};
use crate::stock::StockShape;
use crate::stock_sim::carry::{Held, first_held};
use crate::stock_sim::{self, Backend, Dexel, SimOp, Stock};
use crate::tools::{ToolKind, catalog};
use crate::world::new_world;
use flecs_ecs::prelude::{Entity, World};

pub(crate) const TOOL_RADIUS: f64 = 1.0;

pub(crate) fn blank() -> World {
    let world = new_world();
    let stock = StockShape::Box { dx: 4.0, dy: 4.0, dz: 3.0 };
    History::default().execute(&world, SetStock::new(&world, stock, Default::default()).unwrap());
    world
}

pub(crate) fn add_op(world: &World, i: u32, kind: ToolKind, radius: f64, moves: Vec<Move>) -> Entity {
    let tool = format!("tool {i}");
    let mut definition = catalog().into_iter().find(|(name, _)| *name == "EM-0400-2FL").unwrap().1;
    definition.kind = kind;
    definition.diameter = radius * 2.0;
    definition.shank_d = radius * 2.0;
    definition.corner_r = if kind == ToolKind::BullNose { radius * 0.25 } else { 0.0 };
    definition.tip_angle = if matches!(kind, ToolKind::Drill | ToolKind::Taper) { 118.0 } else { 0.0 };
    definition.nose_radius = if kind == ToolKind::Bore { radius * 0.5 } else { 0.0 };
    model::spawn(world, &tool).entity_view(world).set(ToolDef { tool: definition, number: None });
    let name = op_name(i);
    let e = model::spawn(world, &name);
    e.entity_view(world)
        .set(Operation {
            tool,
            src: SrcRef::Stock,
            params: OpParams::Drill {
                break_through: None,
                break_through_from: Default::default(),
                clearance_z: Height::fixed(5.0),
                retract_z: None,
                top_z: Height::fixed(3.0),
                bottom_z: None,
                cycle: crate::drilling::CycleChoice::Drill,
                peck: 0.0,
                dwell: 0.0,
                feed: 120.0,
                plunge_feed: 80.0,
                holes: vec![],
                cross: vec![],
                picks: Default::default(), deep_peck: None,
            },
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
        })
        .set(OperationMeta { order: Some(i), ..Default::default() });
    set_path(world, e, moves);
    e
}

pub(super) fn set_path(world: &World, e: Entity, moves: Vec<Move>) {
    e.entity_view(world).set(Toolpath::new(ClPath { moves, ..Default::default() }, vec![]));
}

pub(crate) fn op_name(i: u32) -> String {
    format!("op {i}")
}

pub(crate) fn feed(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(120.0))
}

pub(crate) fn pass(y: f64, z: f64) -> Move {
    feed(Point3::new(-2.0, y, z), Point3::new(2.0, y, z))
}

pub(crate) fn assert_grid_bits(actual: &Dexel, expected: &Dexel) {
    assert_eq!((actual.nx, actual.ny), (expected.nx, expected.ny));
    for (a, b) in [
        (actual.x0, expected.x0),
        (actual.y0, expected.y0),
        (actual.stock_z, expected.stock_z),
        (actual.cell, expected.cell),
    ] {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for k in 0..actual.nx * actual.ny {
        assert_eq!(actual.top_at(k).to_bits(), expected.top_at(k).to_bits(), "column {k}");
    }
}

/// The two batch readings at the same consumer, using the old choice of
/// atom, cell, drill/mill chunks and final box cap.
pub(crate) fn batch(world: &World, name: &str, radius: f64, stage_mask: bool) -> (Dexel, Dexel) {
    let ahead: Vec<_> = chain_of(world, name, None, true).unwrap().into_ops().into_iter().filter(|a| a.cut).collect();
    let min_r = ahead.iter()
        .map(|a| if stage_mask { a.radius } else { a.nose.unwrap_or(a.radius) })
        .filter(|r| *r > 0.0)
        .fold(radius, f64::min);
    let mut left = first_held(world, None, min_r).unwrap();
    let Held::Plain(Stock::Column(raw)) = &left else { panic!("expected a column blank") };
    let mut sure = raw.clone();
    let tips = nose_tips(&ahead);
    let ops = if stage_mask {
        ahead.iter().map(|a| (SimOp {
            moves: &a.moves,
            radius: a.radius,
            ball: a.ball,
            cone: a.cone,
            corner: a.corner,
        }, a.drill)).collect()
    } else {
        atoms(&ahead, &tips)
    };
    simulate_ahead(&mut left, &ops).unwrap();
    let mut left = left.into_tops().unwrap();
    stock_sim::simulate_sure(&mut sure, &ops.iter().map(|(op, _)| *op).collect::<Vec<_>>()).unwrap();
    if !stage_mask && let Some(bounds) = stock_sim::stock_box_xy(world, None) {
        let cover_ops: Vec<_> = ops.iter().filter(|(_, drill)| !drill).map(|(op, _)| *op).collect();
        if let Some(top) = stock_sim::sure_box_top(&cover_ops, bounds, left.stock_z) {
            stock_sim::cap_finite_top(&mut left, top);
            stock_sim::cap_finite_top(&mut sure, top);
        }
    }
    (left, sure)
}

pub(crate) fn verify_plan(world: &World, i: u32, radius: f64) -> rest::PriorPlan {
    rest::prior_plan(world, &op_name(i), None, radius).unwrap().unwrap()
}

fn read_prefixes(world: &World, end: u32, radius: f64) {
    for i in 1..=end {
        let plan = verify_plan(world, i, radius);
        let rest = rest::stage_prior(world, &op_name(i), None, radius).unwrap();
        rest.simulate().unwrap();
        plan.simulate().unwrap();
        plan.simulate_sure().unwrap();
    }
}

#[test]
fn stock_chain_sweeps_one_suffix_per_grid_kind_and_cell() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let first = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        let second = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
        add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let store = super::store::of(&world);
        let warm = |radius| read_prefixes(&world, 3, radius);
        warm(TOOL_RADIUS);
        let cold = store.stats();
        assert_eq!(cold.0, 6, "three cutting operations times two grid kinds");
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), cold, "an unchanged regeneration makes no sweeps or misses");

        let before_rename = rest::prior_digest(&world, &op_name(3), None);
        first.entity_view(&world).set(crate::schema::Name("renamed predecessor".into()));
        assert_ne!(rest::prior_digest(&world, &op_name(3), None), before_rename);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), cold, "the stock key does not read operation names");

        set_path(&world, second, vec![pass(0.0, 1.25)]);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats().0 - cold.0, 4, "only the changed operation and its suffix sweep");
        let edited = store.stats();
        set_path(&world, second, vec![pass(0.0, 1.0)]);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), edited, "undo content reuses the first chain");

        warm(TOOL_RADIUS * 0.5);
        assert_eq!(store.stats().0 - edited.0, 6, "each cell needs its own prefix states");
    });
}

#[test]
fn stock_chain_path_changes_below_stamp_resolution_are_visible() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let cut = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let original = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        let stamp = model::toolpath_of(&world, &cut).unwrap().path_sig();
        set_path(&world, cut, vec![pass(0.0, 1.000_000_25)]);
        assert_eq!(model::toolpath_of(&world, &cut).unwrap().path_sig(), stamp);
        let revised = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        let (expected, _) = batch(&world, &op_name(1), TOOL_RADIUS, false);
        assert_grid_bits(&revised, &expected);
        let column = revised.col(Point2::new(0.0, 0.0)).unwrap();
        assert_ne!(original.top_at(column).to_bits(), revised.top_at(column).to_bits());

        let mut posed = pass(0.0, 1.000_000_25);
        posed.axis = Some([1.0, 0.0, 0.0]);
        set_path(&world, cut, vec![posed]);
        assert_eq!(model::toolpath_of(&world, &cut).unwrap().path_sig(), stamp);
        let error = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap_err();
        assert!(error.contains(stock_sim::POSED_REFUSAL), "{error}");
    });
}
