//! Native caption controls in the custom application bar.

use egui::accesskit::Role;

use super::*;

fn rect(h: &Harness<'static, ShellUi>, label: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::Button, label).rect()
}

/// The custom frame reserves the three native-caption slots. A decorated
/// fallback draws no duplicate window controls.
#[test]
fn the_caption_controls_only_show_for_a_custom_title_bar() {
    let mut decorated = shell_harness();
    decorated.run_steps(3);
    for label in ["Minimize", "Maximize", "Close window"] {
        assert!(
            decorated.query_by_role_and_label(Role::Button, label).is_none(),
            "the decorated fallback has its own {label} control"
        );
    }
    let mut custom = shell_harness();
    custom.state_mut().state.custom_titlebar = true;
    custom.run_steps(3);
    let minimize = rect(&custom, "Minimize");
    let maximize = rect(&custom, "Maximize");
    let close = rect(&custom, "Close window");
    assert!(minimize.right() <= maximize.left() + 1.0);
    assert!(maximize.right() <= close.left() + 1.0);
    assert_eq!(close.width(), camcraft_ui_kit::window_chrome::BUTTON_WIDTH);
    assert!(
        rect(&custom, super::super::settings_drop::SETTINGS).right()
            <= minimize.left() + 1.0,
        "application controls leave the 138-point caption reserve"
    );
}

/// Window Minimize is a viewport command. Window Close queues the guarded
/// Quit command and therefore protects dirty documents.
#[test]
fn the_caption_controls_run_window_actions_and_guard_close() {
    let mut h = shell_harness();
    h.state_mut().state.custom_titlebar = true;
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Minimize").click();
    h.step();
    assert!(
        h.output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport
                .commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::Minimized(true)))),
        "Minimize sends the window command"
    );
    h.get_by_role_and_label(Role::Button, "Close window").click();
    h.run_steps(3);
    assert!(
        h.state().state.unsaved_prompt.is_some(),
        "Close asks before it discards the generated document"
    );
}

#[test]
fn tab_reaches_the_close_caption_and_enter_runs_the_guarded_quit() {
    use camcraft_ui_kit::window_chrome::{Caption, caption_id};

    let mut h = shell_harness();
    h.state_mut().state.custom_titlebar = true;
    h.run_steps(3);
    h.ctx.memory_mut(|memory| memory.request_focus(caption_id(Caption::Maximize)));
    h.run_steps(2);
    assert_eq!(h.ctx.memory(|memory| memory.focused()), Some(caption_id(Caption::Maximize)));
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(h.ctx.memory(|memory| memory.focused()), Some(caption_id(Caption::Close)));
    assert!(h.state().state.unsaved_prompt.is_none());
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().state.unsaved_prompt.is_some(), "Enter runs guarded Quit");
}
