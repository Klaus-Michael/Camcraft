//! #8476: a window or prompt on top owns the scene keys. Delete with the
//! Tool library open must not delete the model selected behind it, the same
//! key still deletes once no window is open, every holder window holds it,
//! and the File menu's keys (Ctrl+S) still fire. Driven through the shell's
//! own keyboard layer, as a real frame runs it.
//! Provenance: our own keyboard law; no vendor material consulted.
//!
//! Gate map: covers ui::egui_app::panes::key_owner.

use std::path::PathBuf;

use egui::{Event, Key, Modifiers, Vec2};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::Kind;
use camcraft_app::machine_modes::SwitchFindings;
use camcraft_app::model;

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, DxfSource, DxfUnitsPrompt, State, StepUnitsAsk};

/// One model, imported and selected, as a Browser click leaves it.
fn with_block() -> State {
    let mut state = State::new();
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("Block", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0))),
    );
    state.doc_version += 1;
    state.pending.push_back(CommandKind::Select(Some("Block".into())));
    state.drain_actions();
    state
}

/// The keyboard layer, then the drain: the shell's order.
fn frame(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
    st.drain_actions();
}

/// The keyboard layer alone: a queued file dialog never runs (rfd modals),
/// and no drain closes a window whose subject is missing.
fn keys_only(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
}

fn press(state: State, body: fn(&mut egui::Ui, &mut State), key: Key, mods: Modifiers) -> Harness<'static, State> {
    let mut harness = Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(body, state);
    harness.run();
    harness.state_mut().pending.clear();
    harness.input_mut().events.push(Event::ModifiersChanged(mods));
    let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods };
    harness.input_mut().events.push(event);
    harness.run_steps(2);
    harness
}

fn press_delete(state: State) -> Harness<'static, State> {
    press(state, frame, Key::Delete, Modifiers::NONE)
}

fn has_block(state: &State) -> bool {
    model::find_by_name(&state.world, "Block").is_some()
}

#[test]
fn delete_with_the_tool_library_open_keeps_the_model_behind_it() {
    let mut state = with_block();
    state.open_tool_library();
    assert!(state.tool_library.is_some(), "the Tool library opens");

    let harness = press_delete(state);
    let st = harness.state();
    assert!(has_block(st), "Delete in Tool library removed Block behind it");
    assert!(st.tool_library.is_some(), "the window stays open");
    let status = st.status.to_string();
    assert!(
        status.contains("Del did nothing") && status.contains("Tool library"),
        "the held key says why on the status line: {status}"
    );
}

#[test]
fn delete_with_no_window_open_still_deletes_the_selection() {
    let state = with_block();
    assert!(has_block(&state), "the fixture imports Block");
    assert!(state.tool_library.is_none(), "no window is open");

    let harness = press_delete(state);
    assert!(!has_block(harness.state()), "Delete with no window on top deletes the selected model");
}

// #8747: the two prompts the shell tracks in `kit_prompt` but `HOLDERS` did
// not list held the scene keys behind them like every holder window.
#[test]
fn delete_with_the_step_units_prompt_open_keeps_the_model_behind_it() {
    let mut state = with_block();
    state.step_units_ask = Some(StepUnitsAsk { path: PathBuf::from("part.step"), as_fixture: None });
    assert!(state.step_units_ask.is_some(), "the STEP units prompt opens");

    let harness = press_delete(state);
    let st = harness.state();
    assert!(has_block(st), "Delete behind the STEP units prompt removed Block");
    assert!(st.step_units_ask.is_some(), "the prompt stays open");
    let status = st.status.to_string();
    assert!(
        status.contains("Del did nothing") && status.contains("STEP units"),
        "the held key says why on the status line: {status}"
    );
}

#[test]
fn delete_with_the_overwrite_prompt_open_keeps_the_model_behind_it() {
    let mut state = with_block();
    state.save_guard.held = Some(PathBuf::from("part.camproj"));
    assert!(state.save_guard.held.is_some(), "the Overwrite prompt opens");

    let harness = press_delete(state);
    let st = harness.state();
    assert!(has_block(st), "Delete behind the Overwrite prompt removed Block");
    assert!(st.save_guard.held.is_some(), "the prompt stays open");
    let status = st.status.to_string();
    assert!(
        status.contains("Del did nothing") && status.contains("Overwrite"),
        "the held key says why on the status line: {status}"
    );
}

#[test]
fn ctrl_s_still_queues_save_with_the_tool_library_open() {
    let mut state = with_block();
    state.open_tool_library();
    let harness = press(state, keys_only, Key::S, Modifiers::COMMAND);
    assert!(
        harness.state().pending.iter().any(|c| matches!(c, CommandKind::SaveProjectDialog)),
        "a File menu key is not a scene key: Ctrl+S saves with the Tool library open"
    );
}

/// A holder title and how its window opens in a test.
type Opener = (&'static str, fn(&mut State));

/// How each holder window opens in a test, by its title in `HOLDERS`.
const OPENERS: [Opener; 14] = [
    ("Tool library", |s| s.open_tool_library()),
    ("Tool shape", |s| s.tool_shape_editor = Some("Block".into())),
    ("New tool", |s| s.guided_tool = Some(crate::state::guided_tool::GuidedTool::new(s))),
    ("Fixture library", |s| s.open_profile_fixture_dialog("Setup1".into())),
    ("Machine editor", |s| {
        s.machine_editor = Some(crate::egui_app::machine_editor::MachineEditor {
            path: String::new(),
            machine: Default::default(),
        })
    }),
    ("Machines", |s| s.machines_pane.window = Some("Setup1".into())),
    ("Post", |s| s.post_dialog = Some(crate::egui_app::post_dialog::PostDialogState::open(s))),
    ("Post process", |s| s.post_window = Some("Setup1".into())),
    ("New setup", |s| s.setups_ui.guide = Some(crate::state::guided_setup::GuidedSetup::new(s, Vec::new()))),
    ("Settings", |s| s.settings.open = true),
    ("Panel setups", |s| s.panel_setups_open = true),
    ("Unsaved changes", |s| s.unsaved_prompt = Some(CommandKind::FrameAll)),
    ("DXF units", |s| {
        let source = DxfSource::Path("part.dxf".into());
        s.dxf_units_prompt = Some(DxfUnitsPrompt { source, setup: None, width: 10.0, height: 10.0 });
    }),
    ("Machine mode", |s| {
        let facts = SwitchFindings { kind: Kind::Mill, target: None, affected: 1, unfit: Vec::new(), post: None };
        s.mode_prompt = Some(crate::machine_modes::ModeSwitch { caption: "Mill", machine: "Mill", facts });
    }),
];

#[test]
fn every_holder_window_holds_delete() {
    let titles: Vec<&str> = super::panes::HOLDERS.iter().map(|(t, _)| *t).collect();
    let opened: Vec<&str> = OPENERS.iter().map(|(t, _)| *t).collect();
    assert_eq!(titles, opened, "each holder window has its opener here");

    for ((title, open), (_, is_open)) in OPENERS.iter().zip(super::panes::HOLDERS.iter()) {
        let mut state = with_block();
        open(&mut state);
        assert!(is_open(&state), "{title}: the window opens");
        let harness = press(state, keys_only, Key::Delete, Modifiers::NONE);
        let st = harness.state();
        assert!(
            !st.pending.iter().any(|c| matches!(c, CommandKind::DeleteSelected)),
            "Delete with the {title} window open queued a delete of Block behind it"
        );
        let status = st.status.to_string();
        assert!(status.contains(title), "{title}: the status line names the window: {status}");
    }
}
