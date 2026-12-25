//! #3592 in the shell: a setup whose machine is an AC trunnion shows its
//! Machine page's "Trunnion mount" rows - the machine file's A pivot, the
//! setup's own pivot and the point the work offset is set on - and each
//! edit is one undoable command (`SetupTrunnion`). A machine that is no
//! AC trunnion draws none of it.
//! Provenance: our own tests over our own shell; no vendor material.

use super::*;
use crate::egui_app::setup_trunnion_page::{DATUM, HEADING, STATE_OWN};
use crate::state::SetupPage;
use camcraft_app::setup_trunnion::{self, WorkDatum};

const FILE_PIVOT: [f64; 3] = [0.0, 12.5, -45.0];

/// An XYZ mill with an A table rotary about X that carries a C rotary.
fn trunnion_mch() -> String {
    serde_json::json!({
        "general": { "model": "XYZAC TRUNNION", "vendor": "Camcraft", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "sign_convention": "table_rh",
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "pivot": FILE_PIVOT,
                  "travel": { "min": -110.0, "max": 30.0 },
                  "parts": [{ "id": "c", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0], "offset": [0.0, 0.0, 20.0],
                              "travel": { "min": -360.0, "max": 360.0 } }] },
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -200.0, "max": 200.0 },
                  "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -150.0, "max": 150.0 } }] },
                { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -200.0, "max": 0.0 }, "safe_retract": 0.0,
                  "parts": [{ "id": "head", "name": "head", "type": "head", "spindle": { "min_speed": 1000.0, "max_speed": 18000.0 } }] }
            ] }]
        } },
        "controller": { "rtcp": false },
        "tooling": { "number_of_tools": 16 }
    })
    .to_string()
}

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

#[test]
fn the_trunnion_mount_is_one_undoable_command() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let datum = Some(WorkDatum::Machine([100.0, 0.0, -100.0]));
    let pivot = Some([310.0, 75.0, -162.5]);
    run(&mut state, CommandKind::SetupTrunnion { setup: "Setup1".into(), pivot, datum });
    assert_eq!(setup_trunnion::stated(&state.world, Some("Setup1")), (pivot, datum));
    run(&mut state, CommandKind::SetupTrunnion { setup: "Setup1".into(), pivot: Some([f64::NAN, 0.0, 0.0]), datum });
    assert_eq!(setup_trunnion::stated(&state.world, Some("Setup1")), (pivot, datum), "a figure that is not finite is refused");
    run(&mut state, CommandKind::Undo);
    assert_eq!(setup_trunnion::stated(&state.world, Some("Setup1")), (None, None));
}

#[test]
fn the_machine_page_shows_the_trunnion_rows_and_states_the_pivot() {
    // The rows stand under the machine and rotary rows: a 1000 px window
    // keeps them over the page footer.
    let mut harness = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    let dir = std::env::temp_dir().join(format!("camcraft-3592-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the machine folder");
    let mch = dir.join("ac.mch");
    std::fs::write(&mch, trunnion_mch()).expect("write the machine file");
    harness.state_mut().state.pending.push_back(CommandKind::LoadMachineFile(mch.clone()));
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(3);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    assert!(harness.query_by_label(HEADING).is_some(), "the section is drawn");
    assert!(harness.query_by_label("A pivot X 0.0000 Y 12.5000 Z -45.0000 mm").is_some());
    assert!(harness.query_by_role_and_label(egui::accesskit::Role::ComboBox, DATUM).is_some(), "the work-datum choice is drawn");
    assert!(harness.query_by_label("Trunnion pivot X").is_none(), "no pivot fields until the setup states one");
    harness.get_by_label(STATE_OWN).scroll_to_me();
    harness.run_steps(10);
    harness.get_by_label(STATE_OWN).click();
    harness.run_steps(2);
    let stated = setup_trunnion::stated(&harness.state().state.world, Some("Setup1"));
    assert_eq!(stated, (Some(FILE_PIVOT), None), "stated from the machine file's pivot");
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("The program is written from the work offset at").is_some(), "the resolved datum is shown");
    for axis in ["X", "Y", "Z"] {
        assert!(harness.query_by_label(&format!("Trunnion pivot {axis}")).is_some(), "the {axis} field is drawn");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_machine_that_is_no_trunnion_draws_no_trunnion_rows() {
    let mut harness = shell_harness();
    harness.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    assert!(harness.query_by_label(HEADING).is_none());
}

/// #5038: the three pivot fields go through the seam's commit policy. Each
/// holds more digits than it shows; focus in and out without typing
/// queues no command and keeps the stored bits.
#[test]
fn trunnion_pivot_fields_left_untouched_send_no_command() {
    use super::untouched_fields::{Leave, click_in_and_out};
    let mut harness = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    let dir = std::env::temp_dir().join(format!("camcraft-5038-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the machine folder");
    let mch = dir.join("ac.mch");
    std::fs::write(&mch, trunnion_mch()).expect("write the machine file");
    let pivot = Some([310.123_456_789, 75.987_654_321, -162.555_555_555]);
    {
        let st = &mut harness.state_mut().state;
        st.pending.push_back(CommandKind::LoadMachineFile(mch));
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::SetupTrunnion { setup: "Setup1".into(), pivot, datum: None });
    }
    harness.run_steps(3);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    harness.get_by_label(STATE_OWN).scroll_to_me();
    harness.run_steps(10);
    for axis in ["X", "Y", "Z"] {
        let label = format!("Trunnion pivot {axis}");
        let done = harness.state().state.history.done_len();
        click_in_and_out(&mut harness, &label, 0, Leave::Tab, "");
        assert_eq!(harness.state().state.history.done_len(), done, "{label}: history");
        assert!(harness.state().state.pending.is_empty(), "{label}: no command queued");
    }
    let stated = setup_trunnion::stated(&harness.state().state.world, Some("Setup1")).0;
    assert_eq!(stated.map(|p| p.map(f64::to_bits)), pivot.map(|p| p.map(f64::to_bits)), "the pivot keeps its bits");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #5465 review: the pivot rows share `xyz_rows` with the rotary pivot
/// rows, so one drag of a field is one `SetupTrunnion` and one undo step
/// (before, the seam field sent one command a drag frame).
#[test]
fn one_drag_of_a_trunnion_pivot_field_is_one_undo_step() {
    let mut harness = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    let dir = std::env::temp_dir().join(format!("camcraft-5465-trunnion-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the machine folder");
    let mch = dir.join("ac.mch");
    std::fs::write(&mch, trunnion_mch()).expect("write the machine file");
    let pivot = Some(FILE_PIVOT);
    {
        let st = &mut harness.state_mut().state;
        st.pending.push_back(CommandKind::LoadMachineFile(mch));
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::SetupTrunnion { setup: "Setup1".into(), pivot, datum: None });
    }
    harness.run_steps(3);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    harness.get_by_label(STATE_OWN).scroll_to_me();
    harness.run_steps(10);
    let before = harness.state().state.history.done_len();
    let at = harness.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Trunnion pivot X").rect().center();
    harness.drag_at(at);
    harness.run();
    for dx in [10.0, 20.0, 30.0, 40.0] {
        harness.hover_at(at + Vec2::new(dx, 0.0));
        harness.run();
    }
    harness.drop_at(at + Vec2::new(40.0, 0.0));
    harness.run_steps(3);
    let x = setup_trunnion::stated(&harness.state().state.world, Some("Setup1")).0.map(|p| p[0]).unwrap_or_default();
    assert!(x > 1.0, "the drag moved X: {x}");
    assert_eq!(harness.state().state.history.done_len(), before + 1, "one drag, one undo step");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The trunnion page on Setup1 with `pivot` and `datum` stated.
fn trunnion_page(tag: &str, pivot: Option<[f64; 3]>, datum: Option<WorkDatum>) -> (Harness<'static, ShellUi>, std::path::PathBuf) {
    let mut harness = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    let dir = std::env::temp_dir().join(format!("camcraft-5465-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the machine folder");
    let mch = dir.join("ac.mch");
    std::fs::write(&mch, trunnion_mch()).expect("write the machine file");
    {
        let st = &mut harness.state_mut().state;
        st.pending.push_back(CommandKind::LoadMachineFile(mch));
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::SetupTrunnion { setup: "Setup1".into(), pivot, datum });
    }
    harness.run_steps(3);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    harness.run_steps(2);
    harness.get_by_label(STATE_OWN).scroll_to_me();
    harness.run_steps(10);
    (harness, dir)
}

/// #5465 delta review: an arrow step in a trunnion pivot field commits at
/// once, as on main.
#[test]
fn an_arrow_step_in_a_trunnion_pivot_field_commits_at_once() {
    let (mut h, dir) = trunnion_page("step", Some(FILE_PIVOT), None);
    let before = h.state().state.history.done_len();
    let field = egui::accesskit::Role::SpinButton;
    h.get_by_role_and_label(field, "Trunnion pivot X").scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(field, "Trunnion pivot X").click();
    h.run();
    h.key_press(Key::ArrowUp);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(3);
    let x = setup_trunnion::stated(&h.state().state.world, Some("Setup1")).0.map(|p| p[0]).unwrap_or_default();
    assert!((x - 0.1).abs() < 1e-9, "the step lands: {x}");
    assert_eq!(h.state().state.history.done_len(), before + 1, "one command");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The work datum's rows share the helper: a typed X is one command.
#[test]
fn a_typed_work_datum_x_is_one_command() {
    let (mut h, dir) = trunnion_page("datum", None, Some(WorkDatum::Machine([100.0, 0.0, -100.0])));
    let before = h.state().state.history.done_len();
    let field = egui::accesskit::Role::SpinButton;
    h.get_by_role_and_label(field, "Work datum X").scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(field, "Work datum X").click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(field, "Work datum X").type_text("120");
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(3);
    let datum = setup_trunnion::stated(&h.state().state.world, Some("Setup1")).1;
    assert_eq!(datum, Some(WorkDatum::Machine([120.0, 0.0, -100.0])), "the typed X lands");
    assert_eq!(h.state().state.history.done_len(), before + 1, "one command");
    let _ = std::fs::remove_dir_all(&dir);
}
