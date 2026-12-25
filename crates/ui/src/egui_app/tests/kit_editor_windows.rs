//! #5958 (part 5): the machine editor and the tool shape editor draw
//! through the kit's `Window`. The kit's title row names each window and
//! its close button drops the draft; Enter and Escape never apply or drop
//! it. The machine editor's Apply and Revert stand in the kit footer. The
//! editors consume no key: Escape reaches the window or prompt on top.
//! Provenance: our own tests over our own windows; no vendor material.
//!
//! Gate map (#5958): covers ui::egui_app::kit_window, ui::egui_app::machine_editor,
//! ui::egui_app::pages.

use super::*;
use crate::egui_app::machine_editor::MachineEditor;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;
type MachineH = Harness<'static, crate::state::State>;

/// The editor over the first shipped machine, mounted at `kit.mch`.
fn machine_harness() -> MachineH {
    let mut state = crate::state::State::new();
    let first = camcraft_app::machine::library::builtins().into_iter().next().expect("a shipped machine").name;
    state.pending.push_back(CommandKind::LoadBuiltinMachine(first));
    state.drain_actions();
    let m = camcraft_app::machine::of(&state.world).1.expect("the machine is mounted");
    state.machine_editor = Some(MachineEditor { path: "kit.mch".to_owned(), machine: m });
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(900.0, 900.0))
        .build_ui_state(crate::egui_app::machine_editor::test_frame(), state);
    h.run_steps(3);
    h
}

fn press_machine(h: &mut MachineH, key: egui::Key) {
    h.key_press(key);
    h.step();
    h.run_steps(2);
}

fn queued_apply(h: &MachineH) -> usize {
    h.state().pending.iter().filter(|c| matches!(c, CommandKind::EditMachineApply { .. })).count()
}

#[test]
fn the_machine_editor_is_a_kit_window_and_its_title_row_close_drops_the_draft() {
    let mut h = machine_harness();
    let title = format!("Machine: {}", h.state().machine_editor.as_ref().map(|e| e.machine.model.clone()).unwrap_or_default());
    let win = h.query_all_by_role(Role::Window).find(|n| n.accesskit_node().label().as_deref() == Some(title.as_str()));
    let rect = win.expect("the machine editor window is titled by its machine").rect();
    let close = h
        .get_all_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE)
        .find(|b| rect.expand(1.0).contains_rect(b.rect()))
        .expect("the kit title row has its close button");
    close.click();
    h.run_steps(3);
    assert!(h.state().machine_editor.is_none(), "the close button drops the draft");
    assert_eq!(queued_apply(&h), 0, "closing queues no command");
}

#[test]
fn enter_and_escape_never_apply_or_drop_the_machine_draft() {
    let mut h = machine_harness();
    press_machine(&mut h, egui::Key::Enter);
    assert!(h.state().machine_editor.is_some(), "Enter leaves the draft open");
    assert_eq!(queued_apply(&h), 0, "Enter applies nothing");
    press_machine(&mut h, egui::Key::Escape);
    assert!(h.state().machine_editor.is_some(), "Escape never throws the draft away");
    assert_eq!(queued_apply(&h), 0, "Escape applies nothing");
}

#[test]
fn the_footer_apply_queues_the_edit_and_keeps_the_draft_for_the_verdict() {
    let mut h = machine_harness();
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    assert_eq!(queued_apply(&h), 1, "Apply queues one EditMachineApply");
    assert!(h.state().machine_editor.is_some(), "the draft waits for the command's verdict");
}

#[test]
fn the_footer_revert_puts_the_mounted_machine_back_into_the_draft() {
    let mut h = machine_harness();
    let mounted = camcraft_app::machine::of(&h.state().world).1.expect("mounted").model;
    if let Some(e) = h.state_mut().machine_editor.as_mut() {
        e.machine.model = "edited in the draft".to_owned();
    }
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Revert to mounted").click();
    h.run_steps(3);
    let now = h.state().machine_editor.as_ref().map(|e| e.machine.model.clone());
    assert_eq!(now, Some(mounted), "Revert restores the mounted machine");
    assert_eq!(queued_apply(&h), 0, "Revert queues no command");
}

const TOOL: &str = "EM-0600-4FL";

fn shape_harness() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    h.run_steps(3);
    h
}

fn press_shell(h: &mut H, key: egui::Key) {
    h.key_press(key);
    h.step();
    h.run_steps(2);
}

#[test]
fn the_tool_shape_editor_closes_by_its_title_row_and_never_by_a_key() {
    let mut h = shape_harness();
    press_shell(&mut h, egui::Key::Enter);
    press_shell(&mut h, egui::Key::Escape);
    assert!(h.state().state.tool_shape_editor.is_some(), "Enter and Escape leave the shape editor open");
    let title = format!("Tool shape: {TOOL}");
    let win = h
        .query_all_by_role(Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some(title.as_str()))
        .expect("the shape window");
    // #7413: the window's own close, not a pane's under the wider window.
    let close = win
        .query_all_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE)
        .next()
        .expect("the kit title row has its close button");
    close.click();
    h.run_steps(3);
    assert!(h.state().state.tool_shape_editor.is_none(), "the title row's close closes the shape editor");
}

/// Both editors open over the shell, as the shell draws them first.
fn both_editors() -> H {
    let mut h = shape_harness();
    h.state_mut().state.machine_editor =
        Some(MachineEditor { path: "kit.mch".to_owned(), machine: camcraft_app::machine::Machine::default() });
    h.run_steps(3);
    h
}

#[test]
fn escape_closes_tips_over_the_editors_and_leaves_them_open() {
    let mut h = both_editors();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    press_shell(&mut h, egui::Key::Escape);
    assert!(!h.state().state.tips_open, "Escape closes the window on top of the editors");
    assert!(h.state().state.machine_editor.is_some(), "the machine draft stays");
    assert!(h.state().state.tool_shape_editor.is_some(), "the shape editor stays");
}

#[test]
fn escape_cancels_the_unsaved_prompt_over_the_editors() {
    let mut h = both_editors();
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    h.run_steps(3);
    press_shell(&mut h, egui::Key::Escape);
    assert!(h.state().state.unsaved_prompt.is_none(), "Escape reaches the prompt: Cancel");
    assert!(h.state().state.machine_editor.is_some() && h.state().state.tool_shape_editor.is_some(), "the editors stay");
}

#[test]
fn a_tool_refusal_stands_in_the_shape_window_above_the_shape() {
    let mut h = shape_harness();
    h.state_mut().state.refuse(crate::state::ErrorScope::Tool, "Pinned tool refusal.".to_owned());
    h.run_steps(3);
    let title = format!("Tool shape: {TOOL}");
    let node = h
        .query_all_by_role(Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some(title.as_str()))
        .expect("the shape window");
    let win = node.rect();
    // #6300: the window's own line is the word; the reason is a row of the
    // card. #7413: none of the window's own nodes says the reason, and the
    // window at its default size stands clear of the reason row, which
    // stays in sight.
    assert!(node.query_all_by_label_contains("Pinned tool refusal.").next().is_none(), "the reason is not inside the window");
    let rows: Vec<egui::Rect> = h.query_all_by_label_contains("Pinned tool refusal.").map(|n| n.rect()).collect();
    assert!(!rows.is_empty(), "the Issues card shows the reason");
    assert!(rows.iter().all(|r| !win.intersects(*r)), "the window {win:?} covers the reason row {rows:?}");
    let msg = h
        .query_all_by_label("Refused - see Issues")
        .map(|n| n.rect())
        .find(|r| win.contains_rect(*r))
        .unwrap_or_else(|| panic!("the refusal is not on screen inside the window {win:?}"));
    let first_tab = h.get_by_label("Body").rect();
    assert!(msg.bottom() <= first_tab.top() + 1.0, "the refusal {msg:?} stands above the shape {first_tab:?}");
}
