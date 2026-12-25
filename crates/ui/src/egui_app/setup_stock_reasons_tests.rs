//! #6300: the Issues rows of a refused stock carry (`issues_card::stock_reasons`):
//! built once per input (a still frame builds nothing; each input of the
//! refusal rebuilds them), one row for one reason, the Note only for the
//! setup whose Settings page is open, and the pill count. Any turn carries
//! since #5435, so a setup on its own machine is the refusal here.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::issues_card (stock_reasons, sim_rows).

use camcraft_app::commands::{
    AlignPartToSetup, CreateSetup, ImportModel, LoadMachine, SetSetupMachine, SetSetupStockSource, SetStock,
};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::Machine;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{harness, two_setups};
use crate::egui_app::issues_card::rows::{Counts, Fix, IssueRow, Level, collect};
use crate::state::{SetupPage, State, UiTarget};

/// A part and `n` plain setups, none placed against another: all hold the
/// part alike, so each takes its own stock and nothing is refused.
fn plain(n: usize) -> State {
    let mut st = State::new();
    let w = &st.world;
    let part = ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0)));
    st.history.execute(w, part);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let stock = SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock");
    st.history.execute(w, stock);
    for _ in 0..n {
        let s = CreateSetup::new(&st.world, None, None).expect("setup");
        st.history.execute(&st.world, s);
    }
    st
}

/// Turn `setup` about Z (no edit revision is bumped: the key must see it).
fn turn(st: &mut State, setup: &str, deg: f64) {
    let c = AlignPartToSetup::angles(&st.world, setup, [0.0, 0.0, deg]).expect("align");
    st.history.execute(&st.world, c);
}

/// Put `setup` on its own machine `file`: the carry into it crosses a
/// machine change and is refused. A machine change is an edit: the
/// revision covers the machines.
fn on_machine(st: &mut State, setup: &str, file: &str) {
    let c = SetSetupMachine::new(&st.world, setup, Some((file.into(), None))).expect("own machine");
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

fn stock_rows(st: &State) -> Vec<IssueRow> {
    collect(st).into_iter().filter(|r| matches!(r.fix, Fix::ShowStockSource(_))).collect()
}

fn builds(st: &State) -> usize {
    st.checks_cache.stock.builds()
}

#[test]
fn a_still_frame_builds_nothing() {
    let mut st = plain(2);
    turn(&mut st, "Setup2", 30.0);
    on_machine(&mut st, "Setup2", "other.mch");
    assert_eq!(stock_rows(&st).len(), 1);
    assert_eq!(builds(&st), 1);
    for _ in 0..5 {
        assert_eq!(collect(&st).iter().filter(|r| r.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL)).count(), 1);
    }
    assert_eq!(builds(&st), 1, "frames without an input change build nothing");
    // The page gate is read on each frame and builds nothing either.
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    stock_rows(&st);
    assert_eq!(builds(&st), 1);
}

#[test]
fn a_turn_carries_and_a_machine_change_and_its_undo_change_the_rows() {
    let mut st = plain(2);
    // No machine: the unstated machine is a mill, so a plain carry is no issue.
    assert!(camcraft_app::setup_mount::machine_of(&st.world, Some("Setup2")).1.is_none());
    assert!(stock_rows(&st).is_empty(), "no machine and the same hold: no row");
    let failed = Counts::of(&st).failed;
    let n = builds(&st);
    // #5435: a turn by any angle carries. No edit revision is bumped: the
    // key holds the alignment, so the turn alone rebuilds the rows (#6300).
    turn(&mut st, "Setup2", 30.0);
    assert!(stock_rows(&st).is_empty(), "a 30 degree turn carries: no row");
    assert_eq!(builds(&st), n + 1, "the turn alone rebuilds the rows, no edit revision");
    on_machine(&mut st, "Setup2", "other.mch");
    let rows = stock_rows(&st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].level, Level::Failed);
    assert_eq!(Counts::of(&st).failed, failed + 1, "the pill counts the new failed row once");
    let built = builds(&st);
    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    assert!(stock_rows(&st).is_empty(), "undo takes the row away");
    assert_eq!(builds(&st), built + 1);
}

#[test]
fn the_stock_pick_changes_the_rows() {
    let mut st = plain(2);
    turn(&mut st, "Setup2", 30.0);
    on_machine(&mut st, "Setup2", "other.mch");
    assert_eq!(stock_rows(&st).len(), 1);
    let own = SetSetupStockSource::new(&st.world, "Setup2", StockSource::Own).expect("own stock");
    st.history.execute(&st.world, own);
    assert!(stock_rows(&st).is_empty(), "its own stock, page closed: no row");
    assert!(st.history.undo(&st.world));
    assert_eq!(stock_rows(&st).len(), 1, "undo takes the carried stock again");
}

#[test]
fn the_setup_order_changes_the_rows() {
    let mut st = plain(3);
    assert!(stock_rows(&st).is_empty());
    let mv = ReorderSetup::new(&st.world, "Setup3", 1).expect("move Setup3 before Setup2");
    st.history.execute(&st.world, mv);
    turn(&mut st, "Setup2", 30.0);
    on_machine(&mut st, "Setup2", "other.mch");
    let rows = stock_rows(&st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].cause.contains("what Setup3 leaves behind"), "Setup3 now stands before Setup2: {}", rows[0].cause);
}

#[test]
fn a_machine_that_is_not_a_mill_and_its_removal_change_the_rows() {
    let mut st = plain(2);
    turn(&mut st, "Setup2", 30.0);
    assert!(stock_rows(&st).is_empty(), "no machine: the turned carry is no issue (#5435)");
    let lathe = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
    let load = LoadMachine::new(&st.world, "lathe.mch".into(), Some(lathe)).expect("lathe");
    st.history.execute(&st.world, load);
    let rows = stock_rows(&st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].cause.contains("lathe"), "the machine kind is named: {}", rows[0].cause);
    let clear = LoadMachine::new(&st.world, String::new(), None).expect("clear");
    st.history.execute(&st.world, clear);
    assert!(stock_rows(&st).is_empty(), "no machine: no row again");
}

#[test]
fn setups_on_two_machines_are_refused_by_name() {
    let mut st = plain(2);
    turn(&mut st, "Setup2", 30.0);
    on_machine(&mut st, "Setup2", "other.mch");
    let rows = stock_rows(&st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].cause.contains(CARRY_MACHINE_CHANGE_REFUSAL), "the machine change is named: {}", rows[0].cause);
}

#[test]
fn the_note_shows_only_for_the_setup_whose_page_is_open() {
    let mut st = plain(3);
    turn(&mut st, "Setup2", 30.0);
    turn(&mut st, "Setup3", 60.0);
    on_machine(&mut st, "Setup2", "a.mch");
    on_machine(&mut st, "Setup3", "b.mch");
    for s in ["Setup2", "Setup3"] {
        let own = SetSetupStockSource::new(&st.world, s, StockSource::Own).expect("own stock");
        st.history.execute(&st.world, own);
    }
    assert!(stock_rows(&st).is_empty(), "no page open: no note");
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup3".into(), SetupPage::Settings));
    let rows = stock_rows(&st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].fix, Fix::ShowStockSource("Setup3".into()));
    assert_eq!(rows[0].level, Level::Note);
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    let rows = stock_rows(&st);
    assert_eq!(rows.iter().map(|r| r.fix.clone()).collect::<Vec<_>>(), [Fix::ShowStockSource("Setup2".into())]);
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup2".into(), SetupPage::Fixtures));
    assert!(stock_rows(&st).is_empty(), "another page of the setup: no note");
}

#[test]
fn the_enabled_option_has_no_refusal_hover() {
    let mut h = harness(two_setups());
    h.run();
    let carried = h.get_by(|n| n.label().as_deref() == Some("What Setup1 leaves behind"));
    assert!(!carried.accesskit_node().is_disabled());
    carried.hover();
    h.run_steps(4);
    assert!(h.query_by_label("Refused - see Issues").is_none());
}

#[test]
fn one_reason_is_one_row_and_the_count_stays_one() {
    let mut st = two_setups();
    on_machine(&mut st, "Setup2", "other.mch");
    // The stale row of an operation says why that operation is stale: another fact.
    let said =
        collect(&st).iter().filter(|r| r.level != Level::Stale && r.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL)).count();
    assert_eq!(said, 1, "the stock row and the sim rows say the refusal once: {:?}", collect(&st));
    assert!(stock_rows(&st).iter().all(|r| r.level == Level::Failed));
}
