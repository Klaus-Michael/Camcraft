//! #5958: the Post dialog on the kit window - which keys answer it. Enter
//! belongs to the fields and never posts or applies; Escape and the header's
//! close button close it without queueing a command.
//!
//! Provenance: our own tests over the dialog and the kit window; no vendor material.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use camcraft_app::schema::{BetweenSetups, EndUnits, PostOptions, ThreadingOutput};
use camcraft_app::setup_post_options;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

pub(super) fn frame(ui: &mut egui::Ui, st: &mut State) {
    // The kit window draws kit faces: install them once per context (#5958).
    let fonts = egui::Id::unique("post-dialog-tests-fonts");
    if ui.ctx().data(|d| d.get_temp::<bool>(fonts)).is_none() {
        super::theme::apply(ui.ctx());
        ui.ctx().data_mut(|d| d.insert_temp(fonts, true));
    }
    super::panes::shortcuts(ui, st);
    st.drain_actions();
    super::post_dialog::window(ui.ctx(), st);
}

fn open() -> Harness<'static, State> {
    let mut state = State::new();
    state.pending.push_back(CommandKind::PostProgramDialog);
    state.drain_actions();
    let mut h = Harness::builder().with_size(Vec2::new(1100.0, 900.0)).build_ui_state(frame, state);
    h.run();
    h
}

fn press(h: &mut Harness<'static, State>, key: Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
}

/// Enter does not pick Post or Apply, with no field focused: the dialog
/// stays open and queues nothing.
#[test]
fn enter_never_posts_or_applies() {
    let mut h = open();
    let done = h.state().history.done_len();
    press(&mut h, Key::Enter);
    assert!(h.state().post_dialog.is_some(), "Enter leaves the dialog open");
    assert!(h.state().pending.is_empty(), "Enter queues no command");
    assert_eq!(h.state().history.done_len(), done, "Enter changes nothing");
}

/// The same with a text field focused (the way a user types a value and
/// presses Enter): the field keeps Enter, nothing posts or applies.
#[test]
fn enter_in_a_focused_field_never_posts_or_applies() {
    let mut h = open();
    let done = h.state().history.done_len();
    h.get_by_role_and_label(Role::TextInput, "Program number").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Program number").type_text("7");
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.state().post_dialog.is_some(), "Enter leaves the dialog open");
    assert!(h.state().pending.is_empty(), "Enter queues no command");
    assert_eq!(h.state().history.done_len(), done, "Enter changes nothing");
}

/// Escape closes the dialog and queues nothing.
#[test]
fn escape_closes_the_dialog_without_a_command() {
    let mut h = open();
    press(&mut h, Key::Escape);
    assert!(h.state().post_dialog.is_none(), "Escape closes the dialog");
    assert!(h.state().pending.is_empty(), "Escape queues no command");
}

/// The header's close button (the kit's, named by its word from the one
/// kit catalog list, `layout/kit_text.rs`, #5958) closes the dialog and
/// queues nothing.
#[test]
fn the_header_close_button_closes_the_dialog() {
    let mut h = open();
    h.get_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE).click();
    h.run_steps(3);
    assert!(h.state().post_dialog.is_none(), "the close button closes the dialog");
    assert!(h.state().pending.is_empty(), "the close button queues no command");
}

/// Cancel closes the dialog and queues nothing.
#[test]
fn cancel_closes_the_dialog_without_a_command() {
    let mut h = open();
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(h.state().post_dialog.is_none(), "Cancel closes the dialog");
    assert!(h.state().pending.is_empty(), "Cancel queues no command");
}

fn picker_dialog(size: Vec2, post: Option<&str>) -> Harness<'static, State> {
    let mut state = State::new();
    if let Some(post) = post {
        state.pending.push_back(CommandKind::SelectPostNamed(post.to_owned()));
    }
    state.pending.push_back(CommandKind::PostProgramDialog);
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, state);
    h.run_steps(3);
    h
}

fn draft(h: &Harness<'_, State>) -> PostOptions {
    h.state().post_dialog.as_ref().expect("Post stays open").options
}

fn saved(h: &Harness<'_, State>) -> PostOptions {
    setup_post_options::document(&h.state().world)
}

fn popup_row_is_focused(h: &Harness<'_, State>, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().is_focused()
}

fn arrow_to_row(h: &mut Harness<'static, State>, row: &str) {
    for _ in 0..4 {
        if popup_row_is_focused(h, row) {
            break;
        }
        press(h, Key::ArrowDown);
    }
    assert!(popup_row_is_focused(h, row), "Down reaches {row}");
}

fn assert_picker_focus(h: &Harness<'_, State>, name: &str) {
    let trigger = h.get_by_role_and_label(Role::ComboBox, name);
    assert!(trigger.accesskit_node().is_focused(), "{name} trigger owns focus");
}

fn exercise_picker(
    h: &mut Harness<'static, State>,
    previous: (Role, &str),
    name: &str,
    first: &str,
    second: &str,
    expected: PostOptions,
) {
    h.get_by_role_and_label(previous.0, previous.1).focus();
    h.run_steps(2);
    press(h, Key::Tab);
    assert_picker_focus(h, name);

    let before = draft(h);
    let committed = saved(h);
    press(h, Key::Enter);
    arrow_to_row(h, first);
    press(h, Key::Tab);
    assert!(popup_row_is_focused(h, second), "Tab reaches {second}");
    press(h, Key::ArrowUp);
    assert!(popup_row_is_focused(h, first), "Up returns to {first}");
    press(h, Key::ArrowDown);
    assert!(popup_row_is_focused(h, second), "Down returns to {second}");
    assert_eq!(draft(h), before, "focus alone makes no pick in {name}");
    press(h, Key::Space);
    assert_eq!(draft(h), expected, "Space picks {second} in {name}");
    assert_eq!(saved(h), committed, "a pick is a draft until Apply");
    assert!(h.query_by_role_and_label(Role::Button, second).is_none(), "a key pick closes {name}");
    assert_picker_focus(h, name);

    press(h, Key::Space);
    assert!(h.query_by_role_and_label(Role::Button, second).is_some(), "Space opens {name}");
    press(h, Key::Escape);
    assert!(h.query_by_role_and_label(Role::Button, second).is_none(), "Escape closes {name}");
    assert_eq!(draft(h), expected, "Escape keeps the draft and the dialog");
    assert_picker_focus(h, name);
}

fn apply_picker_changes(h: &mut Harness<'static, State>, before: PostOptions, after: PostOptions) {
    let done = h.state().history.done_len();
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    assert_eq!(saved(h), after, "Apply writes all the picker changes");
    assert_eq!(h.state().history.done_len(), done + 1, "Apply is one undo step");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(saved(h), before, "Undo restores the previous document options");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run_steps(3);
    assert_eq!(saved(h), after, "Redo restores exactly the applied options");
}

#[test]
fn post_program_pickers_take_keys_and_apply_undoably_at_workspace_size() {
    let mut h = picker_dialog(Vec2::new(1366.0, 768.0), None);
    let before = saved(&h);
    let output = PostOptions { per_op: true, ..before };
    let between = PostOptions { between_setups: BetweenSetups::OptionalStop, ..output };
    let units = PostOptions { end_units: EndUnits::Inch, ..between };
    exercise_picker(&mut h, (Role::TextInput, "Program comment"), "Output", "One program", "One file per operation", output);
    exercise_picker(&mut h, (Role::ComboBox, "Output"), "Between setups", "Pause (M0)", "Optional stop (M1)", between);
    exercise_picker(&mut h, (Role::ComboBox, "Between setups"), "End units", "Leave modal", "Inch (G20)", units);
    apply_picker_changes(&mut h, before, units);

    h.state_mut().pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(3);
    assert_eq!(draft(&h), units, "a reopened Post dialog reads the redone options");
    let output = h.get_by_role_and_label(Role::ComboBox, "Output");
    output.focus();
    h.run_steps(2);
    press(&mut h, Key::Space);
    arrow_to_row(&mut h, "One program");
    press(&mut h, Key::Enter);
    let second = PostOptions { per_op: false, ..units };
    assert_eq!(draft(&h), second, "Enter can choose a different output after redo");
    assert!(h.query_by_role_and_label(Role::Button, "One program").is_none());
    assert_picker_focus(&h, "Output");
    apply_picker_changes(&mut h, units, second);
}

#[test]
fn post_threading_picker_takes_keys_and_applies_undoably_in_a_narrow_window() {
    let mut h = picker_dialog(Vec2::new(800.0, 768.0), Some("Fanuc Lathe"));
    let before = saved(&h);
    let after = PostOptions { threading: ThreadingOutput::G76Cycle, ..before };
    exercise_picker(&mut h, (Role::ComboBox, "Between setups"), "Threading", "G32 passes", "G76 cycle", after);
    apply_picker_changes(&mut h, before, after);
}

#[test]
fn post_picker_does_not_survive_a_document_replacement_or_another_dialog() {
    let mut h = picker_dialog(Vec2::new(1366.0, 768.0), None);
    let before = draft(&h);
    let choice = "One file per operation";
    h.get_by_role_and_label(Role::ComboBox, "Output").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, choice).is_some());

    let old_version = h.state().doc_version;
    h.state_mut().pending.extend([CommandKind::NewDocument, CommandKind::PostProgramDialog]);
    h.run_steps(3);
    assert_ne!(h.state().doc_version, old_version, "New replaced the document");
    assert_eq!(draft(&h), before, "the new document opened with default options");
    assert!(h.query_by_role_and_label(Role::Button, choice).is_none(), "a new Post dialog has no stale picker");

    h.get_by_role_and_label(Role::ComboBox, "Output").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, choice).is_some());
    h.state_mut().open_tool_library();
    h.run_steps(3);
    assert!(h.state().tool_library.is_some(), "another dialog opened");
    assert!(h.query_by_role_and_label(Role::Button, choice).is_none(), "the old picker dismissed");
    h.state_mut().close_tool_library();
    h.run_steps(3);
    assert_eq!(draft(&h), before, "closing the library returns to the unchanged Post draft");
    assert!(h.query_by_role_and_label(Role::Button, choice).is_none(), "the picker stays closed");
    h.pick_choice("Output", choice);
    assert!(draft(&h).per_op, "a fresh pointer pick still works after dismissal");
    assert_eq!(saved(&h), before, "the fresh pick is still only a draft");
}
