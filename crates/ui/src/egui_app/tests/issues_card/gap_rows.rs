//! #8329: a block modelled 2 mm over its plate has one row in Issues, the
//! Fixture check does not pass, and the row's button confirms the gap in one
//! undo step.
//! Gate map: covers ui::egui_app::issues_card (gap_rows, checks, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, InsertAccessory, InsertPlate, LoadMachine, PlatePlacement, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::egui_app::issues_card::checks::{self, Check, Verdict};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::State;

const TOOL: &str = "EM-1000-4FL";

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Default::default() }
}

/// A faced 60 x 48 x 12 block on a 3 mm block, over a plate with its top at
/// `plate`.
fn job(plate: f64) -> State {
    let mut st = State::new();
    let (w, h) = (&st.world, &mut st.history);
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    h.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("machine"));
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 48.0, dz: 12.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(w, AddTool::new(w, TOOL, tool).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 6.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(11.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(w, CreateOperation::new(w, "Top", TOOL, SrcRef::Stock, face).expect("op"));
    h.execute(w, GenerateOperation::new(w, "Top").expect("generate"));
    let block = Accessory::Block { length: 30.0, width: 30.0, height: 3.0 };
    h.execute(w, InsertAccessory::new(w, &block, None, AccessoryPlacement::At(at(0.0, 0.0, -3.0))).expect("block"));
    let params = camcraft_app::plate::preset("12 x 12 in").expect("preset").params();
    h.execute(w, InsertPlate::new(w, &params, None, PlatePlacement::At(at(-152.4, -152.4, plate))).expect("plate"));
    st
}

fn gap_rows(st: &State) -> Vec<rows::IssueRow> {
    rows::collect(st).into_iter().filter(|r| matches!(r.fix, Fix::ConfirmGap(_))).collect()
}

fn fixture(st: &State) -> Verdict {
    checks::collect(st).into_iter().find(|r| r.check == Check::Fixture).map(|r| r.verdict).expect("a Fixture row")
}

#[test]
fn a_gap_has_a_row_and_its_button_confirms_it_in_one_undo_step() {
    let mut st = job(-5.0);
    let found = gap_rows(&st);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].level == Level::Failed && found[0].cause.contains("2.000 mm"), "{found:?}");
    assert_eq!(fixture(&st), Verdict::Failed);
    let gate = camcraft_app::posting::verification_gate(&st.world);
    assert!(gate.iter().any(|p| found[0].cause.starts_with(p.as_str())), "the post says the same: {gate:?}");

    crate::egui_app::issues_card::apply(&mut st, found[0].fix.clone());
    assert!(gap_rows(&st).is_empty());
    assert_ne!(fixture(&st), Verdict::Failed);
    let (w, h) = (&st.world, &mut st.history);
    h.undo(w);
    st.doc_version += 1;
    assert_eq!(gap_rows(&st).len(), 1);
}

#[test]
fn a_block_on_its_plate_has_no_row() {
    let st = job(-3.0);
    assert!(gap_rows(&st).is_empty());
    assert_ne!(fixture(&st), Verdict::Failed);
}
