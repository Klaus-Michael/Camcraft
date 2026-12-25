//! #5958: the confirm prompts draw through the kit's `Confirm`. Each
//! answer reaches the command queue, Escape is Cancel, and Enter answers
//! nothing: a decision prompt has no default answer (#6176).
//! Provenance: our own tests over our own shell; no vendor material.
//!
//! Gate map (#5958): covers ui::egui_app::kit_prompt,
//! ui::egui_app::overwrite_prompt, ui::egui_app::dxf_units_dialog,
//! ui::egui_app::step_units_prompt, ui::egui_app::unsaved_prompt,
//! ui::egui_app::machine_mode_prompt.

use super::*;
use crate::state::CommandKind;

fn held_overwrite() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.save_guard.held = Some(std::path::PathBuf::from("job.camproj"));
    h.run_steps(3);
    h
}

#[test]
fn overwrite_prompt_offers_its_three_answers_through_the_kit() {
    let h = held_overwrite();
    let modal = h.ctx.memory(|m| m.area_rect(egui::Id::unique("overwrite-prompt"))).expect("the prompt is laid out");
    for label in ["Save As", "Overwrite", "Cancel"] {
        let inside = h.get_all_by_role_and_label(egui::accesskit::Role::Button, label).any(|b| modal.contains_rect(b.rect()));
        assert!(inside, "button {label:?} stands in the prompt");
    }
}

/// One Enter press as the shell receives it, then exactly one frame, so the
/// queue still holds what the prompt answered.
fn press_enter_once(h: &mut Harness<'static, ShellUi>) {
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
}

#[test]
fn enter_on_the_overwrite_prompt_answers_nothing() {
    let mut h = held_overwrite();
    press_enter_once(&mut h);
    let st = &h.state().state;
    assert!(st.save_guard.held.is_some(), "the question stays");
    assert!(st.pending.is_empty(), "Enter queued neither Save As nor a write over the file");
    h.run_steps(2);
    assert!(h.state().state.save_guard.held.is_some(), "the question still stays a frame later");
}

#[test]
fn the_save_as_button_answers_save_as() {
    let mut h = held_overwrite();
    // The ribbon has a Save As too: click the prompt's own button.
    let modal = h.ctx.memory(|m| m.area_rect(egui::Id::unique("overwrite-prompt"))).expect("the prompt is laid out");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Save As")
        .find(|b| modal.contains_rect(b.rect()))
        .expect("the prompt's Save As")
        .click();
    h.step();
    let st = &h.state().state;
    assert!(st.save_guard.held.is_none(), "the prompt is answered");
    assert!(st.pending.iter().any(|c| matches!(c, CommandKind::SaveProjectAsDialog)), "Save As queues the Save As dialog");
    assert!(!st.pending.iter().any(|c| matches!(c, CommandKind::SaveProjectFile(_))), "Save As writes nothing over the file");
}

#[test]
fn the_cancel_button_on_the_overwrite_prompt_writes_nothing() {
    let mut h = held_overwrite();
    h.get_by_label("Cancel").click();
    h.step();
    let st = &h.state().state;
    assert!(st.save_guard.held.is_none(), "the prompt is answered");
    assert!(st.pending.is_empty(), "Cancel queues no save");
}

#[test]
fn escape_on_the_overwrite_prompt_cancels_and_writes_nothing() {
    let mut h = held_overwrite();
    h.key_press(egui::Key::Escape);
    h.step();
    let st = &h.state().state;
    assert!(st.save_guard.held.is_none());
    assert!(st.pending.is_empty(), "Escape queues no save");
    assert!(st.status.starts_with("save cancelled"), "{}", st.status);
}

#[test]
fn the_overwrite_button_answers_overwrite() {
    let mut h = held_overwrite();
    h.get_by_label("Overwrite").click();
    h.step();
    let queued = h.state().state.pending.iter().any(|c| matches!(c, CommandKind::SaveProjectFile(_)));
    assert!(queued, "Overwrite queues the save over the file");
}

fn dxf_prompt() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n5\n0\nENDSEC\n0\nEOF\n";
    let source = crate::state::DxfSource::Bytes { name: "free.dxf".into(), data: std::sync::Arc::from(dxf.as_bytes()) };
    h.state_mut().state.pending.push_back(CommandKind::ImportDxf { source, units: None });
    h.run_steps(3);
    h
}

#[test]
fn the_dxf_prompt_states_both_readings_and_cancel_places_nothing() {
    let mut h = dxf_prompt();
    for label in ["Millimeters", "Inches", "Cancel"] {
        assert!(h.query_by_label(label).is_some(), "button {label:?}");
    }
    assert!(h.query_by_label_contains("Read in millimeters").is_some());
    assert!(h.state().state.dxf_units_prompt.is_some());
    h.get_by_label("Cancel").click();
    h.step();
    let queued = h.state().state.pending.iter().any(|c| matches!(c, CommandKind::ResolveDxfUnits(None)));
    assert!(queued, "Cancel places nothing");
}

/// The unit that reaches the queue is the unit of the button that was pressed.
fn dxf_answer(label: &str) -> Option<Option<camcraft_app::units::Unit>> {
    let mut h = dxf_prompt();
    h.get_by_label(label).click();
    h.step();
    h.state().state.pending.iter().find_map(|c| match c {
        CommandKind::ResolveDxfUnits(u) => Some(*u),
        _ => None,
    })
}

#[test]
fn the_dxf_buttons_queue_their_own_unit() {
    use camcraft_app::units::Unit;
    assert_eq!(dxf_answer("Millimeters"), Some(Some(Unit::Millimeters)));
    assert_eq!(dxf_answer("Inches"), Some(Some(Unit::Inches)));
}

#[test]
fn enter_on_the_dxf_prompt_answers_no_unit() {
    let mut h = dxf_prompt();
    press_enter_once(&mut h);
    let st = &h.state().state;
    assert!(!st.pending.iter().any(|c| matches!(c, CommandKind::ResolveDxfUnits(_))), "Enter picks no unit");
    assert!(st.dxf_units_prompt.is_some(), "the question stays");
}

/// The STEP unit prompt with the unsaved prompt drawn over it (the window
/// close request while the unit question waits).
fn stacked() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.step_units_ask =
        Some(crate::state::StepUnitsAsk { path: std::path::PathBuf::from("no-such-dir/plate.step"), as_fixture: None });
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    h.run_steps(3);
    h
}

fn step_answers(h: &Harness<'static, ShellUi>) -> usize {
    h.state().state.pending.iter().filter(|c| matches!(c, CommandKind::ResolveStepUnits(_))).count()
}

#[test]
fn enter_answers_neither_stacked_prompt() {
    let path = std::env::temp_dir().join(format!("camcraft-kit-prompts-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut h = stacked();
    h.state_mut().state.project_path = Some(path.clone());
    press_enter_once(&mut h);
    assert_eq!(step_answers(&h), 0, "the buried unit prompt answered nothing");
    assert!(h.state().state.step_units_ask.is_some(), "the unit question stays");
    h.run_steps(2);
    let written = path.exists();
    let _ = std::fs::remove_file(&path);
    assert!(!written, "Enter saved nothing");
    assert!(h.state().state.unsaved_prompt.is_some(), "the top prompt has no default answer");
}

#[test]
fn only_the_top_prompt_takes_escape() {
    let mut h = stacked();
    h.key_press(egui::Key::Escape);
    h.step();
    assert_eq!(step_answers(&h), 0, "the buried unit prompt answered nothing");
    assert!(h.state().state.step_units_ask.is_some(), "one Escape closes one prompt");
    assert!(h.state().state.unsaved_prompt.is_none(), "the top prompt took Escape");
}

fn held_machine_mode() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::machine_modes::set_machine_mode(&mut h.state_mut().state, camcraft_app::machine::Kind::WireEdm);
    h.run_steps(3);
    h
}

#[test]
fn enter_on_the_machine_mode_prompt_answers_nothing() {
    let mut h = held_machine_mode();
    press_enter_once(&mut h);
    let st = &h.state().state;
    assert!(st.mode_prompt.is_some(), "Enter keeps the question");
    assert!(st.pending.is_empty(), "Enter queues no mode switch");
    assert_eq!(camcraft_app::machine::kind_of(&st.world), camcraft_app::machine::Kind::Mill);
}

#[test]
fn escape_and_new_document_clear_the_machine_mode_prompt() {
    let mut h = held_machine_mode();
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().state.mode_prompt.is_none(), "Escape closes the prompt");
    assert_eq!(camcraft_app::machine::kind_of(&h.state().state.world), camcraft_app::machine::Kind::Mill);

    let mut h = held_machine_mode();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    assert!(h.state().state.mode_prompt.is_none(), "NewDocument retires any held mode prompt");
}

/// #6301: one pin per prompt of the kit order (the confirm, Cancel, then the
/// left action) and of the keys (Enter answers nothing, Escape is Cancel).
fn kit_order(h: &Harness<'static, ShellUi>, id: &str, order: &[&str]) {
    use crate::egui_app::kit_prompt::pin::{assert_kit_order, prompt_rect};
    assert_kit_order(prompt_rect(&h.ctx, id), h.get_all_by_role(egui::accesskit::Role::Button), order);
}

#[test]
fn the_overwrite_prompt_keeps_the_kit_order_and_keys() {
    let mut h = held_overwrite();
    kit_order(&h, "overwrite-prompt", &["Save As", "Cancel", "Overwrite"]);
    press_enter_once(&mut h);
    assert!(h.state().state.save_guard.held.is_some() && h.state().state.pending.is_empty(), "Enter answers nothing");
    h.key_press(egui::Key::Escape);
    h.step();
    assert!(h.state().state.save_guard.held.is_none() && h.state().state.pending.is_empty(), "Escape cancels and saves nothing");
}

#[test]
fn the_dxf_prompt_keeps_the_kit_order_and_keys() {
    let mut h = dxf_prompt();
    kit_order(&h, "dxf-units-prompt", &["Millimeters", "Cancel", "Inches"]);
    press_enter_once(&mut h);
    assert!(!h.state().state.pending.iter().any(|c| matches!(c, CommandKind::ResolveDxfUnits(_))), "Enter picks no unit");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.dxf_units_prompt.is_none(), "Escape answers the question");
    assert!(!st.pending.iter().any(|c| matches!(c, CommandKind::ResolveDxfUnits(Some(_)))), "Escape picks no unit");
}

#[test]
fn the_step_units_prompt_keeps_the_kit_order_and_keys() {
    use crate::egui_app::step_units_prompt::{CANCEL, INCHES, MILLIMETERS};
    let mut h = shell_harness();
    h.state_mut().state.step_units_ask =
        Some(crate::state::StepUnitsAsk { path: std::path::PathBuf::from("no-such-dir/plate.step"), as_fixture: None });
    h.run_steps(3);
    kit_order(&h, "step-units-prompt", &[MILLIMETERS, CANCEL, INCHES]);
    press_enter_once(&mut h);
    assert_eq!(step_answers(&h), 0, "Enter picks no unit");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.step_units_ask.is_none(), "Escape answers the question");
    assert!(!st.pending.iter().any(|c| matches!(c, CommandKind::ResolveStepUnits(Some(_)))), "Escape picks no unit");
}

#[test]
fn the_unsaved_prompt_keeps_the_kit_order_and_keys() {
    let mut h = shell_harness();
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    h.run_steps(3);
    kit_order(&h, "unsaved-prompt", &["Save", "Cancel", "Don't Save"]);
    press_enter_once(&mut h);
    assert!(h.state().state.unsaved_prompt.is_some(), "Enter answers nothing");
    h.key_press(egui::Key::Escape);
    h.step();
    let st = &h.state().state;
    assert!(st.unsaved_prompt.is_none(), "Escape cancels the question");
    assert!(!st.pending.iter().any(|c| matches!(c, CommandKind::NewDocument)), "Cancel starts no new document");
}
