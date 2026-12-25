//! #6571: post selection and setup are in the Post process window, not in
//! Properties. Pins: the Browser's Post node opens the window for its
//! setup; the window holds the post picker and the post options;
//! Properties holds no post control; a close queues nothing.
//! Provenance: our own window law.

use egui::accesskit::Role;

use super::structural::{at, painted};
use super::*;
use crate::egui_app::post_process_window::{IN_WINDOW, TITLE};
use crate::state::SetupPage;

mod library;

type H = Harness<'static, ShellUi>;

fn with_setup() -> H {
    with_setup_at(Vec2::new(1280.0, 720.0))
}

fn with_setup_at(size: Vec2) -> H {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    h
}

#[test]
fn the_window_is_closed_on_a_fresh_state() {
    let mut h = with_setup();
    h.run_steps(2);
    assert!(h.state().state.post_window.is_none());
    assert!(h.query_by_label("Skip pauses and homes").is_none());
}

#[test]
fn the_setup_post_node_opens_the_window_and_keeps_the_properties_subject() {
    let mut h = with_setup();
    let before = h.state().state.ui_target.clone();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some("Setup1"));
    assert_eq!(h.state().state.ui_target, before, "Properties keeps its subject");
    assert!(h.query_by_label("This setup has its own post").is_some(), "the setup's post choice is in the window");
    assert!(h.query_all_by_label("Change...").count() >= 1, "the post line's Change... is in the window");
    assert!(h.query_by_label("Skip pauses and homes").is_some());
}

#[test]
fn properties_shows_no_post_control_for_the_post_page() {
    let mut h = with_setup();
    h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Post);
    h.run_steps(3);
    assert!(h.query_by_label(IN_WINDOW).is_some());
    for control in ["Skip pauses and homes", "Load post (.cps)", "This setup has its own post", "Change..."] {
        assert!(h.query_by_label(control).is_none(), "{control:?} is not in Properties");
    }
}

#[test]
fn the_view_menu_door_opens_the_window_for_the_active_setup() {
    let mut h = with_setup();
    let setup = camcraft_app::setup::active(&h.state().state.world).unwrap_or_default();
    h.state_mut().state.open_post_window(&setup);
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some(setup.as_str()));
}

#[test]
fn the_window_close_drops_it_and_queues_nothing() {
    let mut h = with_setup();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    let queued = h.state().state.pending.len();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.post_window.is_none());
    assert_eq!(h.state().state.pending.len(), queued);
    let _ = TITLE;
}

#[test]
fn a_pick_in_the_window_is_the_command_the_page_queued_before() {
    let mut h = with_setup();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    h.get_by_label("Skip pauses and homes").scroll_to_me();
    h.run_steps(10);
    h.get_by_label("Skip pauses and homes").click();
    h.run_steps(3);
    assert!(camcraft_app::posting::post_options(&h.state().state.world).skip_stops, "the switch reached the world");
}

/// The window law's layout check (#6571, was `layout_page_setup_post`): the
/// setup's post controls are in the window, none of them leaves the screen,
/// and the actions pass the #6191 fit rule.
#[test]
fn layout_window_post_setup() {
    let _g = snapshot_guard();
    let mut h = with_setup();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    let room = h.ctx.content_rect();
    for a in ["This setup has its own post", "Change...", "Skip pauses and homes", "This setup has its own post options"] {
        assert!(h.query_all_by_label(a).next().is_some(), "Post process window: no widget labelled {a:?}");
    }
    // #3996: the Agie inspection section is Agie-only; this setup mounts no Agie machine.
    assert!(h.query_by_label_contains("Agie nominal inspection").is_none(), "no Agie section on a non-Agie setup");
    super::fit_rule::assert_reachable(&mut h, "Post process window", room, &["Change...", "Skip pauses and homes"]);
    assert_setup_columns();
}

/// A taller window exposes the whole form without a scroll between each pair
/// of rows. The control edges come from AccessKit, independent of text padding.
fn assert_setup_columns() {
    let mut h = with_setup_at(Vec2::new(1280.0, 1100.0));
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(6);
    let rect = |role, name| h.get_by_role_and_label(role, name).rect();
    let text = painted(&h);
    let label_x = at(&text, "Program units").x;
    let field_x = rect(Role::Button, "Change...").left();
    let same_edge = |name, left: f32, expected: f32| {
        assert!((left - expected).abs() <= 1.0, "{name}: left edge {left} differs from {expected}");
    };
    assert!(field_x > label_x);
    let post = camcraft_app::posting::post_label(&h.state().state.world);
    same_edge("Post", rect(Role::Label, &post).left(), field_x);
    for (label, role, name) in [
        ("Program units", Role::Button, "Millimeters"),
        ("Output", Role::ComboBox, "Output"),
        ("Program number", Role::TextInput, "Program number"),
        ("Program comment", Role::TextInput, "Program comment"),
        ("End in", Role::ComboBox, "End in"),
        ("Between setups", Role::ComboBox, "Between setups"),
        ("WCS rotation", Role::ComboBox, "WCS rotation"),
    ] {
        same_edge(label, at(&text, label).x, label_x);
        same_edge(name, rect(role, name).left(), field_x);
    }
    let explain = "Explain G-code (add a comment to each block)";
    let checkbox_x = rect(Role::CheckBox, "Skip pauses and homes").left();
    for name in [explain, "Smoothing per operation"] {
        same_edge(name, rect(Role::CheckBox, name).left(), checkbox_x);
    }
    let hint = at(&text, "The program gets longer.");
    assert!(hint.x >= checkbox_x - 1.0 && hint.x < field_x, "hint is under the Explain row");
    assert!(hint.y >= rect(Role::CheckBox, explain).bottom());
    assert!(hint.y < rect(Role::TextInput, "Program number").top());
}
