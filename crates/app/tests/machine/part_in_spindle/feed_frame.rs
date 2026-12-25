//! #6981 (review of 723b20cd3): a part turned in a mill spindle is cut
//! by tools on the table, its path laid on the lathe's meridian, so its
//! X, Y, Z are not the mill's slides. Its feed moves keep the base's
//! slowest-axis rule on the mounted mill and on the default machine (a
//! setup with no machine), word for word; only milling work on a mill is
//! judged per axis.
//! Provenance: our own tests.

use super::*;
use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
use camcraft_app::machine::{AxisLimits, axis_shares};

/// A taper on the +Y meridian at F4000: the per-axis rule passes it on
/// either machine below (Y binds near 4020 and 5025), the base refuses it
/// on Z (1500 on the bench mill, 3000 on the default machine).
fn taper() -> Move {
    Move::new(MoveKind::Feed, Point3::new(0.0, 15.0, 10.0), Point3::new(0.0, 5.0, 9.0), Some(4000.0))
}

/// A plunge on Z at F4000: refused by both rules, so a check that runs
/// at all names it (the control beside the taper).
fn plunge() -> Move {
    Move::new(MoveKind::Feed, Point3::new(0.0, 5.0, 9.0), Point3::new(0.0, 5.0, 8.0), Some(4000.0))
}

fn per_axis_passes(m: &Machine, mv: &Move) -> bool {
    m.move_feed_ceiling(axis_shares(mv)).is_some_and(|c| mv.feed.is_some_and(|f| f <= c.feed))
}

/// Turn Setup1 to part-in-spindle (collet rating, the tool's station),
/// add and generate op `F1` (`tool`, `params`), and lay the taper and the
/// plunge as its cached path (the case, without a generator to reach it).
fn turned_op(world: &World, h: &mut History, tool: &str, params: OpParams) {
    h.execute(world, SetPartInSpindle::new(world, "Setup1", Some(holding())).expect("mode on"));
    h.execute(world, SetSetupWorkholdingRpm::new(world, "Setup1", Some(4000.0)).expect("collet rating"));
    h.execute(world, SetTableStation::put(world, "Setup1", station(tool, 2)).expect("station"));
    h.execute(world, create(world, "F1", tool, params).expect("admitted in the mode"));
    h.execute(world, GenerateOperation::new(world, "F1").expect("generate"));
    let e = model::find_by_name(world, "F1").expect("op exists");
    e.entity_view(world).set(camcraft_app::schema::Toolpath::new(ClPath::new(vec![taper(), plunge()]), Vec::new()));
}

/// The bench mill, stating X/Y 4000 and Z 1500.
fn bench_mill(world: &World, h: &mut History) -> Machine {
    let ax = |n: &str, f: f64| AxisLimits { name: n.into(), feed: Some(f), ..Default::default() };
    let mill = Machine {
        model: "TestBench mill".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("mill".into()),
        spindle_min: Some(100.0),
        spindle_max: Some(10000.0),
        axes: vec![ax("X", 4000.0), ax("Y", 4000.0), ax("Z", 1500.0)],
        ..Default::default()
    };
    h.execute(world, LoadMachine::new(world, "mill.mch".into(), Some(mill.clone())).expect("mill with feeds"));
    assert!(per_axis_passes(&mill, &taper()), "the case under review");
    mill
}

fn feed_findings(world: &World, mill: &Machine) -> Vec<String> {
    let c = camcraft_app::machine::check_document(world, mill).expect("checks");
    c.problems.into_iter().filter(|p| p.contains("feeds")).collect()
}

const BOTH: [&str; 2] = ["F1: move 0 feeds 4000 mm/min, Z tops out at 1500", "F1: move 1 feeds 4000 mm/min, Z tops out at 1500"];

#[test]
fn a_turned_part_on_a_mill_keeps_the_base_refusal() {
    let (world, mut h) = mill_bar();
    let mill = bench_mill(&world, &mut h);
    turned_op(&world, &mut h, INSERT, facing());
    assert_eq!(feed_findings(&world, &mill), BOTH);
}

/// An axial Drill is milling work by kind, but in a turned part its frame
/// is the lathe's too: the setup's work kind, not the op's, decides.
#[test]
fn an_axial_drill_in_a_turned_part_keeps_the_base_refusal() {
    let (world, mut h) = mill_bar();
    let mill = bench_mill(&world, &mut h);
    turned_op(&world, &mut h, DRILL, drill(vec![]));
    assert_eq!(feed_findings(&world, &mill), BOTH);
}

#[test]
fn a_turned_part_with_no_machine_keeps_the_base_refusal_on_the_default_machine() {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("bar stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == INSERT).map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, INSERT, tool).expect("catalog tool"));
    let bar = revolve(&[(0.0, -16.0), (6.0, -16.0), (6.0, 16.0), (0.0, 16.0)], 16, 0.0);
    h.execute(&world, ImportModel::from_mesh("bar", bar));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    turned_op(&world, &mut h, INSERT, facing());
    let problems = gate(&world);
    let line = problems.iter().find(|p| p.starts_with("default machine")).expect("the default machine judges F1");
    assert!(line.contains("F1: move 1 feeds 4000 mm/min, Z tops out at 3000"), "the control: {line}");
    assert!(line.contains("F1: move 0 feeds 4000 mm/min, Z tops out at 3000"), "the taper keeps the base refusal: {line}");
}
