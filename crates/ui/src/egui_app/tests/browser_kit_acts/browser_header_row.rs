//! #6302: the Browser header keeps View, Expand all and Collapse all on one
//! row at the default pane width (the second row hid the tree's top).
//! Gate map: covers ui::egui_app::browser_pane.
//! Provenance: our own test over our own UI; no HSMWorks material.

use camcraft_app::commands::theme_set;
use camcraft_app::schema::ThemeRef;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

const VIEW: &str = "View";
const TOOL_LIBRARY: &str = "Tool library…";
const MACHINES: &str = "Machines…";
const AXES: &str = "Show world origin axes";

type BrowserHarness = Harness<'static, ShellUi>;

fn browser_shell(shell: ShellUi) -> BrowserHarness {
    Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, shell)
}

fn open_view(h: &mut BrowserHarness) {
    h.get_by_role_and_label(Role::ComboBox, VIEW).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, TOOL_LIBRARY);
}

fn view_is_open(h: &BrowserHarness) -> bool {
    h.query_by_role_and_label(Role::CheckBox, AXES).is_some()
}

fn press(h: &mut BrowserHarness, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

#[test]
fn view_expand_all_and_collapse_all_share_one_row_at_the_default_width() {
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(1366.0, 768.0)] {
        let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let view = h.get_by_role_and_label(Role::ComboBox, VIEW).rect();
        let expand = h.get_by_role_and_label(Role::Button, "Expand all").rect();
        let collapse = h.get_by_role_and_label(Role::Button, "Collapse all").rect();
        assert!((view.top() - expand.top()).abs() < 3.0, "View and Expand all on one row: {view:?} {expand:?}");
        assert!((collapse.top() - expand.top()).abs() < 1.0, "Collapse all on the same row: {collapse:?} {expand:?}");
        assert!(view.right() <= expand.left() && expand.right() <= collapse.left(), "in order, no overlap");
    }
}

#[test]
fn view_keyboard_traverses_activates_and_dismisses() {
    let mut h = browser_shell(ShellUi::blank());
    h.get_by_role_and_label(Role::ComboBox, VIEW).focus();
    h.run_steps(2);
    press(&mut h, Key::Tab);
    assert!(h.get_by_role_and_label(Role::Button, "Expand all").is_focused());
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::ComboBox, VIEW).is_focused());

    press(&mut h, Key::Enter);
    assert!(view_is_open(&h), "Enter opens View");
    h.get_by_role_and_label(Role::Button, TOOL_LIBRARY).focus();
    h.run_steps(2);
    press(&mut h, Key::ArrowDown);
    assert!(h.get_by_role_and_label(Role::Button, MACHINES).is_focused());
    press(&mut h, Key::ArrowUp);
    assert!(h.get_by_role_and_label(Role::Button, TOOL_LIBRARY).is_focused());
    press(&mut h, Key::Escape);
    assert!(!view_is_open(&h), "Escape dismisses View");
    assert!(h.get_by_role_and_label(Role::ComboBox, VIEW).is_focused());

    press(&mut h, Key::Space);
    assert!(view_is_open(&h), "Space opens View again");
    let state = &h.state().state;
    let (version, history, axes) = (state.doc_version, state.history.done_len(), state.show_world_axes);
    h.get_by_role_and_label(Role::CheckBox, AXES).focus();
    h.run_steps(2);
    press(&mut h, Key::Space);
    let state = &h.state().state;
    assert_ne!(state.show_world_axes, axes, "Space activates the focused checkbox");
    assert_eq!(state.doc_version, version);
    assert_eq!(state.history.done_len(), history, "view switches do not enter document history");
    assert!(state.pending.is_empty());

    if !view_is_open(&h) {
        open_view(&mut h);
    }
    h.get_by_role_and_label(Role::Button, "Post process…").focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.state().state.post_window.is_some(), "Enter opens the selected window");
    assert!(!view_is_open(&h), "choosing a window closes View");
}

#[test]
fn disabled_view_switches_keep_their_hover_reasons() {
    let mut h = browser_shell(ShellUi::blank());
    h.ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    open_view(&mut h);
    for (name, reason) in [
        ("Show work envelope", "Mount a machine on the active setup to show its work envelope."),
        (crate::operator_side::SWITCH, crate::operator_side::TIP_OFF),
        (crate::machine_view::LABEL, crate::machine_view::TIP_NO_MACHINE),
    ] {
        let row = h.get_by_role_and_label(Role::CheckBox, name);
        assert!(row.accesskit_node().is_disabled(), "{name} is unavailable on an empty document");
        h.hover_at(row.rect().center());
        h.run_steps(4);
        assert!(super::super::structural::painted(&h).iter().any(|(words, _)| words == reason), "{name} explains why it is unavailable");
    }
}

#[test]
fn view_closes_when_document_changes_or_another_dialog_opens() {
    let mut h = browser_shell(ShellUi::blank());
    let version = h.state().state.doc_version;
    open_view(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    assert_ne!(h.state().state.doc_version, version, "the setup changed the document");
    assert!(!view_is_open(&h), "a changed document dismisses View");

    open_view(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(3);
    assert!(h.state().state.post_dialog.is_some(), "Post opens over the Browser");
    assert!(!view_is_open(&h), "the other dialog dismisses View");
}

#[test]
fn narrow_browser_controls_stay_reachable_in_dark_and_light() {
    let _guard = snapshot_guard();
    for theme_name in ["light", "dark"] {
        let mut h = Harness::builder().with_size(Vec2::new(960.0, 640.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme_name.into()));
        h.state_mut().dock.set_width(&Tab::Browser, 160.0);
        h.run_steps(4);
        let card = h.state().dock.rect_of(&Tab::Browser).expect("Browser card");
        for (role, label) in [(Role::ComboBox, VIEW), (Role::Button, "Expand all"), (Role::Button, "Collapse all")] {
            let control = h.get_by_role_and_label(role, label);
            assert!(card.contains_rect(control.rect()), "{theme_name}: {label} fits inside the narrow Browser card");
        }
        open_view(&mut h);
        let projection = h.get_by_role_and_label(Role::Button, "Ortho");
        assert!(h.ctx.content_rect().contains_rect(projection.rect()), "Projection stays reachable outside the narrow card");
        projection.click();
        h.run_steps(3);
        assert_eq!(h.state().state.cam.projection, crate::viewport::ProjectionMode::Orthographic);
    }
}
