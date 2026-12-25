//! #8226: a program of two setups plays over the raw stock block, although
//! the operations of Setup2 use what Setup1 leaves behind. The playback card,
//! the line over the view and Setup2's stock row say so; a program of one
//! setup, a setup on its own stock, a judged sheet and a hidden stock do not
//! say what is not true for them.
//! Behaviour only: labels, no positions or colours.
//! Gate map: covers ui::play_precalc (uncut_stock_note), ui::egui_app::playback_card (draw), ui::egui_app::setup_stock_pick.
//! Provenance: our own tests over our own playback card and setup page.

use super::*;

use camcraft_app::commands::{AlignPartToSetup, DeleteOperation, DeleteSetup, GenerateOperation, SetSetupStockSource};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};

use crate::egui_app::suites::setup_stock_tests::two_setups;
use crate::state::{SetupPage, State, UiTarget};

/// The words on the card, the line over the view, and the setup's stock row.
const CARD: &str = "Uncut stock shown (display only)";
const LINE: &str = "The simulation shows the uncut stock, for display only";
const ROW: &str = "show the uncut Stock node, for display only.";
const CARRIED: &str = "the operations of Setup2 use what Setup1 leaves behind";

fn regenerate(state: &mut State, op: &str) {
    let cmd = GenerateOperation::new(&state.world, op).expect("generate");
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
}

/// Setup2 turned over X, so it takes what Setup1 leaves behind.
fn turned_over() -> State {
    let mut state = two_setups();
    let flip = AlignPartToSetup::preset(&state.world, "Setup2", AlignPreset::FlipX).expect("flip");
    state.history.execute(&state.world, flip);
    regenerate(&mut state, "Face2");
    assert_eq!(setup_stock::effective(&state.world, "Setup2"), Some(StockSource::FromPrevious));
    assert_eq!(setup_stock::carry_refusal(&state.world, "Setup2"), None);
    state
}

/// The whole shell on `state` with the simulation armed: the viewport pass's
/// own call asks for the picture, then the shell draws.
fn playing(state: State) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state = state;
    sh.state.sim = Some(Sim { t: 1.0, playing: false, speed: 1.0 });
    crate::actions::ensure_field_view(&mut sh.state);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, STOP).is_some(), "the playback card is on screen");
    h
}

fn says(h: &Harness<'static, ShellUi>, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

#[test]
fn the_playback_of_a_carried_setup_says_that_the_stock_is_shown_uncut() {
    let mut h = playing(turned_over());
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "the picture is refused");
    assert!(says(&h, CARD), "the card says it");
    assert!(says(&h, "Setup1 \u{b7} Face1"), "and names the setup that plays (#8304), not the active one");
    assert!(says(&h, LINE), "the line over the view says it");
    assert!(says(&h, CARRIED), "and which stock the operations use");
    // The hidden stock has its own line: no block is drawn to speak of.
    let st = &mut h.state_mut().state;
    // Setup1 plays, so the view shows its stock (#8304), not that of the active Setup2.
    let of = |st: &State, setup| camcraft_app::setup::stock_entity_name(&st.world, Some(setup));
    st.hidden_stocks.push(of(st, "Setup2"));
    h.run_steps(2);
    assert!(says(&h, CARD) && !says(&h, crate::play_precalc::STOCK_HIDDEN_NOTE), "the stock of Setup1 is on screen");
    let st = &mut h.state_mut().state;
    st.hidden_stocks.push(of(st, "Setup1"));
    h.run_steps(2);
    assert!(says(&h, crate::play_precalc::STOCK_HIDDEN_NOTE));
    assert!(!says(&h, CARD) && !says(&h, LINE), "no uncut block is on screen");
}

#[test]
fn a_judged_sheet_is_not_called_uncut() {
    let mut state = turned_over();
    crate::actions::toggle_deviate(&mut state);
    assert!(state.program_sim.is_some(), "the sheet stands: {}", *state.status);
    let mut h = playing(state);
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "the picture is refused");
    // The sheet is in the frame of Setup2: while Setup1 plays, its raw block is drawn (#8304).
    assert!(says(&h, CARD) && says(&h, LINE), "Setup1 plays: the block is uncut");
    let st = &mut h.state_mut().state;
    let end = crate::egui_app::shell::cached_script(st).total;
    st.sim = Some(Sim { t: end, playing: false, speed: 1.0 });
    h.run_steps(2);
    assert!(!says(&h, CARD) && !says(&h, LINE), "the sheet is the stock after the program");
}

/// The same document with Setup1 only.
fn one_setup() -> State {
    let mut state = two_setups();
    let op = DeleteOperation::new(&state.world, "Face2").expect("delete Face2");
    state.history.execute(&state.world, op);
    let setup = DeleteSetup::new(&state.world, "Setup2").expect("delete Setup2");
    state.history.execute(&state.world, setup);
    state.doc_version += 1;
    assert_eq!(camcraft_app::setup::names(&state.world), ["Setup1"]);
    state
}

#[test]
fn a_program_of_one_setup_does_not_say_it() {
    let h = playing(one_setup());
    assert!(!matches!(h.state().state.field_view, Some(Err(_))), "the picture is not refused: {}", *h.state().state.status);
    assert!(!says(&h, CARD) && !says(&h, LINE));
    // Another refusal (here no program) is not a program of several setups.
    let h = playing(State::new());
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "refused");
    assert!(!says(&h, CARD) && !says(&h, LINE));
}

/// Two setups in one hold, each on its own stock: the picture is uncut too,
/// but no operation uses a carried stock.
#[test]
fn a_setup_on_its_own_stock_is_not_said_to_use_a_carried_one() {
    let h = playing(two_setups());
    assert!(says(&h, CARD) && says(&h, LINE), "the block is uncut");
    assert!(!says(&h, "leaves behind"), "Setup2 starts from its own stock");
}

/// The setup page alone, as the Properties pane draws it.
fn page(state: State, setup: &'static str) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(700.0, 900.0)).build_ui_state(
        move |ui, st: &mut State| {
            st.ui_target = UiTarget::SetupNode(setup.into(), SetupPage::Settings);
            crate::egui_app::pages::properties(ui, st, &crate::egui_app::theme::current());
        },
        state,
    );
    h.run_steps(3);
    h
}

#[test]
fn the_stock_row_of_a_carried_setup_says_that_the_block_is_uncut() {
    let h = page(turned_over(), "Setup2");
    assert!(h.query_by_label_contains("Incoming from Setup1").is_some(), "the stock row");
    let start = "The operations of this setup start from what Setup1 leaves behind.";
    assert!(h.query_by_label_contains(&format!("{ROW} {start}")).is_some(), "the block, and what the operations use");
    // The first setup starts from its own stock.
    assert!(page(turned_over(), "Setup1").query_by_label_contains(ROW).is_none());
    // Setup2 on its own stock: the block is what its operations use.
    let mut own = turned_over();
    let pick = SetSetupStockSource::new(&own.world, "Setup2", StockSource::Own).expect("own");
    own.history.execute(&own.world, pick);
    own.doc_version += 1;
    assert!(page(own, "Setup2").query_by_label_contains(ROW).is_none());
}

#[test]
fn the_stock_row_is_silent_while_no_uncut_block_is_drawn() {
    let mut judged = turned_over();
    crate::actions::toggle_deviate(&mut judged);
    assert!(judged.program_sim.is_some(), "the sheet stands: {}", *judged.status);
    assert!(page(judged, "Setup2").query_by_label_contains(ROW).is_none(), "the sheet replaces the block");
    let mut traced = turned_over();
    let picture = camcraft_app::stock_view::field_view(&one_setup().world).expect("a traced stock");
    traced.field_view = Some(Ok(std::sync::Arc::new(picture)));
    assert!(page(traced, "Setup2").query_by_label_contains(ROW).is_none(), "the traced stock replaces the block");
}
