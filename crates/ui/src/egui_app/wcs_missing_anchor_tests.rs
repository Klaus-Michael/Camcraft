//! #8578: the text of the Work zero page when the box has no anchor point.
//! The page says why the carried stock is not known, and it asks for a model
//! or a stock only when there is none.
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::wcs_page_tests::page;
use crate::egui_app::test_harness::Harness;
use crate::state::State;
use camcraft_app::commands::{
    ActivateSetup, AddTool, Command, CreateOperation, CreateSetup, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_corner::Read;

const NO_STOCK: &str = "Import a model or set stock to anchor the origin on a point.";

fn run(state: &mut State, command: impl Command + 'static) {
    state.history.execute(&state.world, command);
}

/// How many labels of the page show exactly `text`.
fn labels(h: &Harness<'static, State>, text: &str) -> usize {
    h.query_all_by(|n| n.role() == Role::Label && (n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)))
        .count()
}

/// S2 takes over the stock of S1, and the facing in S1 has no toolpath yet:
/// the stock that S1 leaves is not known.
fn with_unknown_carried_stock() -> State {
    let mut state = State::new();
    let shape = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    let stock = SetStock::new(&state.world, shape, at).expect("stock");
    run(&mut state, stock);
    let s1 = CreateSetup::new(&state.world, Some("S1"), None).expect("S1");
    run(&mut state, s1);
    let s2 = CreateSetup::new(&state.world, Some("S2"), Some("S1")).expect("S2");
    run(&mut state, s2);
    let carry = SetSetupStockSource::new(&state.world, "S2", StockSource::FromPrevious).expect("carry");
    run(&mut state, carry);

    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("tool");
    let tool = AddTool::new(&state.world, "EM-0800-4FL", tool).expect("add tool");
    run(&mut state, tool);
    let first = ActivateSetup::new(&state.world, Some("S1")).expect("S1 active");
    run(&mut state, first);
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        stepover: 8.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(18.0),
        top_z: None,
        stepdown: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    };
    let face = CreateOperation::new(&state.world, "Face1", "EM-0800-4FL", SrcRef::Stock, face).expect("face");
    run(&mut state, face);
    let second = ActivateSetup::new(&state.world, Some("S2")).expect("S2 active");
    run(&mut state, second);
    state
}

#[test]
fn the_page_shows_why_the_carried_stock_is_not_known() {
    let state = with_unknown_carried_stock();
    let Read::Unknown(why) = crate::stock_corner_cache::read(&state, Some("S2")) else {
        panic!("the stock that S1 leaves must not be known here");
    };
    assert!(why.contains("Face1"), "the reason names the operation without a toolpath: {why}");
    let h = page(state);
    assert_eq!(labels(&h, &why), 1, "the page shows the reason one time: {why}");
    assert_eq!(labels(&h, NO_STOCK), 0, "a stock is there, so the page does not ask for one");
}

#[test]
fn an_empty_project_still_asks_for_a_model_or_a_stock() {
    let h = page(State::new());
    assert_eq!(labels(&h, NO_STOCK), 1);
}
