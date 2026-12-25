//! #320 in the surface: the setup page's stock source. The first setup
//! shows no choice; a later one offers "Its own stock" and "What Setup1
//! leaves behind", a click queues `SetSetupStockSource` (never a world
//! poke), Ctrl+Z / Ctrl+Y walk it, the incoming stock's box and volume
//! show once it is picked, and a carry the sim refuses disables the
//! option with its reason.
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use crate::egui_app::test_harness::Harness;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, SetSetupMachine, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;

use crate::egui_app::issues_card::rows::{Fix, Level, collect};
use crate::state::{SetupPage, State, UiTarget};

#[path = "setup_stock_reasons_tests.rs"]
mod reasons;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false, blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn add_face(state: &mut State, name: &str) {
    let op = CreateOperation::new(&state.world, name, TOOL, SrcRef::Stock, face(16.0)).expect("create");
    state.history.execute(&state.world, op);
    let gen_op = GenerateOperation::new(&state.world, name).expect("generate");
    state.history.execute(&state.world, gen_op);
}

/// A 60 x 60 x 16 part in a stock Z -2..18, Setup1 facing the top, and
/// Setup2 (from Setup1's datum, holding the part alike) facing too.
pub(crate) fn two_setups() -> State {
    let mut state = State::new();
    let w = &state.world;
    let part = ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0)));
    state.history.execute(w, part);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let stock = SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock");
    state.history.execute(w, stock);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    let add = AddTool::new(w, TOOL, tool).expect("add tool");
    state.history.execute(w, add);
    let s1 = CreateSetup::new(w, None, None).expect("Setup1");
    state.history.execute(w, s1);
    add_face(&mut state, "Face1");
    let s2 = CreateSetup::new(&state.world, None, Some("Setup1")).expect("Setup2");
    state.history.execute(&state.world, s2);
    add_face(&mut state, "Face2");
    state
}

fn frame(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
    st.drain_actions();
    super::setup_stock_pick::picker(ui, st, "Setup2");
}

fn key(h: &mut Harness<'static, State>, k: Key) {
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(2);
}

pub(super) fn harness(state: State) -> Harness<'static, State> {
    Harness::builder().with_size(Vec2::new(900.0, 400.0)).build_ui_state(frame, state)
}

#[test]
fn the_first_setup_offers_no_choice() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(900.0, 300.0))
        .build_ui_state(|ui, st: &mut State| super::setup_stock_pick::picker(ui, st, "Setup1"), two_setups());
    h.run();
    assert_eq!(h.query_all_by(|n| n.role() == Role::RadioButton).count(), 1, "only its own stock");
    assert!(h.query_by_label_contains("leaves behind").is_none());
    assert!(h.query_by_label_contains("no setup before it").is_some());
}

#[test]
fn picking_what_setup1_leaves_shows_the_incoming_stock_and_undoes() {
    let mut h = harness(two_setups());
    h.run();
    assert!(h.state().pending.is_empty(), "drawing the choice queues nothing");
    assert_eq!(setup_stock::effective(&h.state().world, "Setup2"), Some(StockSource::Own), "same hold: its own stock");
    assert!(h.query_by_label_contains("Incoming from").is_none(), "no incoming stock for its own block");
    h.get_by_label("What Setup1 leaves behind").click();
    h.run();
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::FromPrevious), "the drain lands the pick");
    assert_eq!(h.state().status, "Setup2 stock: What Setup1 leaves behind");
    h.run();
    assert!(
        h.query_by_label_contains("Incoming stock not known yet: Face2").is_some(),
        "the pick moved Face2's inputs: the page says so rather than guess"
    );
    let regen = GenerateOperation::new(&h.state().world, "Face2").expect("regenerate");
    let st = h.state_mut();
    st.history.execute(&st.world, regen);
    st.doc_version += 1;
    h.run();
    // Setup1 faced the block (Z -2..18) to 16: 60 x 60 x 18 reaches Setup2.
    assert!(h.query_by_label_contains("Z -2.000 .. 16.000 mm").is_some(), "the incoming box");
    assert!(h.query_by_label_contains("Incoming volume: 64800.0").is_some(), "the incoming volume");
    key(&mut h, Key::Z); // the regeneration
    key(&mut h, Key::Z); // the pick
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), None, "undo restores the unpicked default");
    key(&mut h, Key::Y);
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::FromPrevious), "redo picks again");
}

#[test]
fn a_refused_carry_disables_the_option_with_its_reason() {
    // #404: Setup2 turns the part over (a different hold carries by
    // default) on its own machine - the body never crosses a machine
    // change (any turn carries since #5435).
    let mut state = two_setups();
    let flip = AlignPartToSetup::preset(&state.world, "Setup2", AlignPreset::FlipX).expect("flip");
    state.history.execute(&state.world, flip);
    let other = SetSetupMachine::builtin(&state.world, "Setup2", "Tormach 770M").expect("Setup2's own machine");
    state.history.execute(&state.world, other);
    let mut h = harness(state);
    h.run();
    let carried =
        h.get_by(|n| n.role() == Role::RadioButton && n.label().as_deref() == Some("What Setup1 leaves behind"));
    assert!(carried.accesskit_node().is_disabled(), "a carry across a machine change cannot be picked");
    carried.hover();
    h.run_steps(4);
    assert!(h.query_by_label("Refused - see Issues").is_some(), "the disabled radio says only the state word");
    // #6300: the page keeps a state word; the reason and the way out are an Issues row.
    assert!(h.query_by_label_contains(CARRY_MACHINE_CHANGE_REFUSAL).is_none(), "no reason sentence on the page");
    assert!(h.query_by_label_contains("Cannot carry what Setup1 leaves behind - see Issues").is_some());
    let rows = collect(h.state());
    let row = rows.iter().find(|r| r.fix == Fix::ShowStockSource("Setup2".into())).expect("the stock row");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{}", row.cause);
    assert!(row.cause.contains("To go on, choose \"Its own stock\" for this setup"), "what to do");
    h.get_by_label("Its own stock (the Stock node)").click();
    h.run();
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::Own), "a new block can still be picked");
    assert!(h.query_by_label_contains("Cannot take what Setup1 leaves behind - see Issues").is_some());
    // An own-stock setup keeps its reason as a Note while its Settings page is open.
    assert!(collect(h.state()).iter().all(|r| r.fix != Fix::ShowStockSource("Setup2".into())), "closed page: no note");
    crate::actions::target(h.state_mut(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    let rows = collect(h.state());
    let note = rows.iter().find(|r| r.fix == Fix::ShowStockSource("Setup2".into())).expect("the note");
    assert_eq!(note.level, Level::Note);
    assert!(note.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{}", note.cause);
}

/// #866: the setup's Settings page speaks the user's words - the
/// active-setup radio no longer says "furniture" (our in-code word for a
/// setup's stock, WCS and fixtures).
#[test]
fn the_settings_page_has_no_in_code_jargon() {
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1200.0)).build_ui_state(
        |ui, st: &mut State| super::setup_pages::page(ui, st, "Setup2", crate::state::SetupPage::Settings),
        two_setups(),
    );
    h.run();
    let radio = h.get_by(|n| n.role() == Role::RadioButton && n.label().as_deref() == Some(super::setup_pages::ACTIVE_SETUP_LABEL));
    assert!(!radio.accesskit_node().is_disabled(), "the active-setup radio is live");
    assert!(h.query_by_label_contains("furniture").is_none(), "no in-code jargon on the page");
}

/// #6300: the Issues row of a setup opens the Settings page of that setup,
/// not the page of the active one.
#[test]
fn the_stock_row_fix_opens_the_settings_page_of_the_named_setup() {
    let mut state = two_setups();
    // A different hold carries by default; any turn carries since #5435,
    // so a machine change is what refuses.
    let skew = AlignPartToSetup::angles(&state.world, "Setup2", [0.0, 0.0, 30.0]).expect("30 degrees about Z");
    state.history.execute(&state.world, skew);
    let other = SetSetupMachine::builtin(&state.world, "Setup2", "Tormach 770M").expect("Setup2's own machine");
    state.history.execute(&state.world, other);
    state.doc_version += 1; // a machine change is an edit: the revision covers the machines
    let act = camcraft_app::commands::ActivateSetup::new(&state.world, Some("Setup1")).expect("Setup1");
    state.history.execute(&state.world, act);
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"), "another setup is active");
    let row = collect(&state).into_iter().find(|r| matches!(r.fix, Fix::ShowStockSource(_))).expect("the stock row");
    assert_eq!(row.fix, Fix::ShowStockSource("Setup2".into()));
    crate::egui_app::issues_card::apply(&mut state, row.fix);
    assert_eq!(state.pane_target(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
}
