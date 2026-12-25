//! #897: the stock simulation's plan reads a spot drill's point as a drill cone (cot of the half angle,
//! the drill flag), the same as a twist drill's, and a center drill is refused by name.
//! Provenance: our own test over cone trigonometry.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::{ToolKind, catalog};
use crate::world::new_world;

fn spot_op() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Spot,
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

/// The plan of a generated spot with a tool of `kind`. No cycle cuts with a
/// center drill, so its path is the spot drill's and the tool is put in after;
/// `plan_ops` is then asked past the freshness gate, which refuses that change.
fn planned(kind: ToolKind, angle: f64) -> Result<Vec<Planned>, String> {
    let world = new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    tool.kind = if kind == ToolKind::CenterDrill { ToolKind::SpotDrill } else { kind };
    tool.tip_angle = angle;
    tool.flute_len = 12.0;
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "S1", "T", SrcRef::Stock, spot_op()).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "S1").expect("generate"));
    if kind == ToolKind::CenterDrill {
        let e = crate::model::find_by_name(&world, "T").expect("the tool");
        let stepped = crate::model::tool_of(&world, &e).map(|t| crate::tools::Tool { kind, tip_diameter: 2.0, width: 3.0, ..t }).expect("a tool");
        e.entity_view(&world).set(crate::schema::ToolDef { tool: stepped, number: Some(1) });
        let op = crate::model::find_by_name(&world, "S1").expect("the operation");
        return plan_ops(&world, &[("S1".to_string(), op)]);
    }
    plan_program(&world)
}

#[test]
fn a_center_drill_is_refused_by_name() {
    let why = planned(ToolKind::CenterDrill, 60.0).err().expect("no plan reads a center drill's pilot");
    assert!(why.contains("S1: tool T: a center drill is not cut yet"), "{why}");
}

#[test]
fn a_spot_drill_plans_its_point_cone_as_a_drill() {
    for (kind, angle, cot) in [(ToolKind::SpotDrill, 90.0, 1.0), (ToolKind::SpotDrill, 120.0, 1.0 / 60.0_f64.to_radians().tan()), (ToolKind::Drill, 90.0, 1.0)] {
        let p = planned(kind, angle).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        assert_eq!(p.len(), 1, "{kind:?}");
        let c = p[0].cone.unwrap_or_else(|| panic!("{kind:?} plans a cone"));
        assert!((c - cot).abs() < 1e-12, "{kind:?} {angle}: cot {c} vs {cot}");
        assert!(p[0].drill, "{kind:?} is a pointed drill");
    }
}

/// #3371: a generated spot whose tool is then swapped for `tool` (the
/// operation doors refuse a flat or ball taper, so no operation generates
/// with one yet), planned past the freshness gate as above.
fn retooled(tool: crate::tools::Tool) -> (Result<Vec<Planned>, String>, f64) {
    let world = new_world();
    planned_on(&world, ToolKind::SpotDrill, 90.0);
    let e = crate::model::find_by_name(&world, "T").expect("the tool");
    e.entity_view(&world).set(crate::schema::ToolDef { tool, number: Some(1) });
    let op = crate::model::find_by_name(&world, "S1").expect("the operation");
    let tip_z = crate::model::toolpath_of(&world, &op).expect("a path").path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    (plan_ops(&world, &[("S1".to_string(), op)]), tip_z)
}

fn planned_on(world: &flecs_ecs::prelude::World, kind: ToolKind, angle: f64) {
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    (tool.kind, tool.tip_angle, tool.flute_len) = (kind, angle, 12.0);
    h.execute(world, AddTool::new(world, "T", tool).expect("tool"));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(world, CreateOperation::new(world, "S1", "T", SrcRef::Stock, spot_op()).expect("create"));
    h.execute(world, GenerateOperation::new(world, "S1").expect("generate"));
}

fn cat(name: &str) -> crate::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).unwrap_or_else(|| panic!("the catalog has {name}"))
}

#[test]
fn a_flat_or_ball_taper_plans_its_tip_and_the_columns_cut_it() {
    use crate::tools::TaperTip;
    let cot = |deg: f64| 1.0 / deg.to_radians().tan();
    // TB-0160-01-R05: a 0.5 mm ball, 1 degree a side. TE-0250-03-F10: a
    // 1 mm face, 3 degrees a side. A sharp chamfer mill keeps its cone.
    for (name, ball, corner, half) in [("TB-0160-01-R05", true, Some(0.5), 1.0), ("TE-0250-03-F10", false, Some(0.5), 3.0), ("CM-0600-90", false, None, 45.0)] {
        let tool = cat(name);
        let r = tool.diameter * 0.5;
        let (plan, tip_z) = retooled(tool);
        let plan = plan.unwrap_or_else(|e| panic!("{name}: {e}"));
        let p = &plan[0];
        assert_eq!((p.ball, p.corner, p.drill), (ball, corner, false), "{name}");
        assert!((p.cone.expect("a cone") - cot(half)).abs() < 1e-9, "{name}");
        // The plan's atom through the column engine: the bottom of the
        // spot near 0.3 mm from the axis stands where the tool's own
        // profile puts it (the ball, at 0.3: 0.5 - sqrt(0.25 - 0.09) = 0.1).
        let mut dex = crate::stock_sim::Dexel::block(-r - 0.5, -r - 0.5, r + 0.5, r + 0.5, 30.0, 0.05).expect("block");
        let op = crate::stock_sim::SimOp { moves: &p.moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner };
        crate::stock_sim::simulate(&mut dex, &[op]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let k = dex.col(Point2::new(0.3, 0.0)).expect("in the block");
        let q = dex.center(k % dex.nx, k / dex.nx);
        let rho = q.x.hypot(q.y);
        assert!((rho - 0.3).abs() < 0.06, "{name}: a column near 0.3 mm, {q:?}");
        let exact = match name {
            "TB-0160-01-R05" => 0.5 - (0.25 - rho * rho).sqrt(),
            "TE-0250-03-F10" => 0.0,
            _ => rho,
        };
        assert!((dex.top_at(k) - tip_z - exact).abs() < 1e-9, "{name}: {} over the tip, the tool's {exact}", dex.top_at(k) - tip_z);
    }
    // A flat tip with a rounded corner is not cut yet: refused by name.
    let rounded = crate::tools::Tool { tip_form: TaperTip::Flat, corner_r: 0.1, ..cat("TE-0250-03-F10") };
    let why = retooled(rounded).0.err().expect("refused");
    assert!(why.contains("S1: tool T: the stock simulation does not cut a flat tip with a 0.1 mm corner radius yet (#3371)"), "{why}");
}
