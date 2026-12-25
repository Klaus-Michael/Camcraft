//! Gate map: covers ui::height_memo.
//! #8491: three setups hand their stock on. A change of the setup in the
//! middle moves the heights and the retract warning of the last one.
//! Provenance: our own fixture after the steps of the issue.

use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, CreateSetup, ImportModel, SetSetupMachine, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{Height, HeightReference as R, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{StockSource, effective, effective_stock_aabb};
use camcraft_app::stock::StockShape;

use crate::operations::retract_note;
use crate::state::State;

const LAST: Option<&str> = Some("Setup3");

fn stock(state: &mut State, setup: &str, lift: f64) {
    let on = ActivateSetup::new(&state.world, Some(setup)).expect("activate");
    state.history.execute(&state.world, on);
    let at = Location { pos: Point3::new(0.0, 0.0, lift), ..Location::default() };
    let set = SetStock::new(&state.world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, at).expect("stock");
    state.history.execute(&state.world, set);
}

fn source(state: &mut State, setup: &str, from: StockSource) {
    let set = SetSetupStockSource::new(&state.world, setup, from).expect("source");
    state.history.execute(&state.world, set);
}

/// Setup1 with its own stock, Setup2 with an own stock 20 mm higher, and
/// Setup3 that takes what Setup2 leaves.
fn chain() -> State {
    let mut state = State::new();
    for name in ["Setup1", "Setup2", "Setup3"] {
        let new = CreateSetup::new(&state.world, Some(name), None).expect("setup");
        state.history.execute(&state.world, new);
    }
    stock(&mut state, "Setup1", 0.0);
    stock(&mut state, "Setup2", 20.0);
    assert_eq!(effective(&state.world, "Setup2"), Some(StockSource::Own), "the fixture: Setup2 has its own stock");
    source(&mut state, "Setup3", StockSource::FromPrevious);
    state
}

/// Clearance: the top of the stock plus 2.
fn clearance() -> Height {
    Height::of(R::TopOfStock, 2.0)
}

fn shown(state: &State) -> Result<f64, &'static str> {
    crate::height_memo::height(&state.world, LAST, Some(&SrcRef::Stock), None, clearance())
}

/// The top of the stock of Setup3, read with no cache.
fn top(state: &State) -> f64 {
    effective_stock_aabb(&state.world, LAST).expect("the stock of Setup3").max.z
}

fn warning(state: &State, retract: f64) -> Option<String> {
    retract_note(&state.world, LAST, Some(&SrcRef::Stock), None, &Height::fixed(retract), &clearance())
}

#[test]
fn a_new_stock_source_in_the_middle_moves_the_heights_and_brings_the_warning() {
    let mut state = chain();
    let high = top(&state);
    let retract = high - 10.0;
    assert_eq!(shown(&state), Ok(high + 2.0));
    assert_eq!(warning(&state, retract), None, "the retract is under the clearance");

    source(&mut state, "Setup2", StockSource::FromPrevious);
    let low = top(&state);
    assert!((high - low - 20.0).abs() < 1e-9, "the fixture: the stock of Setup1 is 20 mm lower ({high}, {low})");
    assert_eq!(shown(&state), Ok(low + 2.0));
    assert!(warning(&state, retract).is_some_and(|w| w.starts_with("above clearance")), "{:?}", warning(&state, retract));

    state.history.undo(&state.world);
    assert_eq!(shown(&state), Ok(high + 2.0), "undo brings the first height back");
}

/// A machine change of the middle setup breaks the chain: the stock of the
/// last setup is not known, so no old number may stay.
#[test]
fn a_break_in_the_middle_leaves_no_old_height() {
    let mut state = chain();
    assert_eq!(shown(&state), Ok(top(&state) + 2.0));
    let lathe = Machine { kind: Some("lathe".into()), ..Default::default() };
    let mount = SetSetupMachine::new(&state.world, "Setup2", Some(("lathe.mch".into(), Some(lathe)))).expect("machine");
    state.history.execute(&state.world, mount);
    assert!(effective_stock_aabb(&state.world, LAST).is_none(), "the fixture breaks the chain");
    assert!(shown(&state).is_err(), "{:?}", shown(&state));

    state.history.undo(&state.world);
    assert_eq!(shown(&state), Ok(top(&state) + 2.0), "undo brings the height back");
}

/// A lean of the middle setup keeps the chain (#5435): the page shows what
/// a read with no cache gives.
#[test]
fn a_lean_in_the_middle_reads_as_a_fresh_read() {
    let mut state = chain();
    let block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 5.0));
    state.history.execute(&state.world, ImportModel::from_mesh("block", block));
    assert_eq!(shown(&state), Ok(top(&state) + 2.0));
    let turn = AlignPartToSetup::angles(&state.world, "Setup2", [0.0, 30.0, 0.0]).expect("turn");
    state.history.execute(&state.world, turn);
    assert_eq!(shown(&state), Ok(top(&state) + 2.0));
}

/// A still frame reads the geometry one time.
#[test]
fn a_still_chain_resolves_nothing_again() {
    let state = chain();
    let first = shown(&state);
    let builds = crate::height_memo::builds();
    assert_eq!(shown(&state), first);
    assert_eq!(crate::height_memo::builds(), builds);
}
