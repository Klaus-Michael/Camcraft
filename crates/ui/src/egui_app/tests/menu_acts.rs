//! #5959: each kind of kit menu row of the app bar runs what the old row
//! ran - Help > Tips and Keyboard shortcuts, the kit Help button's User
//! guide, File settings and Quit, and Home. The File and Help popups do not
//! leave the old menu-bar controls in the title bar.
//! Gate map: covers ui::egui_app::panes (menu_rows, menu_bar, app_bar,
//! app_bar_row).
//! Provenance: our own tests over our own menus; no vendor material.

use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

/// The most frames a kit menu or flyout takes to show its rows (it
/// measures for one frame first).
const MAX_FRAMES: usize = 12;

/// Run frames until `done` holds, at most `MAX_FRAMES`. Gives whether it held.
pub(super) fn run_until(h: &mut H, done: impl Fn(&H) -> bool) -> bool {
    for _ in 0..MAX_FRAMES {
        if done(h) {
            return true;
        }
        h.step();
    }
    done(h)
}

/// The tops of the nodes of `role` and `label`: a menu row is the one that
/// is new after its menu opened (the ribbon can have a twin).
fn tops(h: &H, role: Role, label: &str) -> Vec<i32> {
    h.query_all_by_role_and_label(role, label).map(|n| n.rect().top().round() as i32).collect()
}

/// Click the node of `role` and `label` that is not in `before`, once it shows.
fn pick_new(h: &mut H, role: Role, label: &str, before: &[i32]) {
    let shows = |h: &H| tops(h, role, label).iter().any(|t| !before.contains(t));
    assert!(run_until(h, shows), "the menu row {label:?} shows");
    let node = h
        .query_all_by_role_and_label(role, label)
        .find(|n| !before.contains(&(n.rect().top().round() as i32)))
        .unwrap_or_else(|| panic!("the menu row {label:?}"));
    node.click();
}

/// Open the bar menu `title`, then click its row `row` (through the
/// flyout `via`, when it is in one).
fn pick(h: &mut H, title: &str, via: Option<&str>, row: &str) {
    let before_via = via.map(|v| tops(h, Role::Button, v)).unwrap_or_default();
    let before = tops(h, Role::Button, row);
    let title = if title == "Help" {
        panes::HELP.to_owned()
    } else {
        format!("{title} menu")
    };
    h.get_by_role_and_label(Role::Button, &title).click();
    if let Some(v) = via {
        pick_new(h, Role::Button, v, &before_via);
    }
    pick_new(h, Role::Button, row, &before);
}

#[test]
fn help_menu_rows_open_tips_and_the_shortcuts_window() {
    let mut h = shell_harness();
    h.run();
    pick(&mut h, "Help", None, "Tips");
    assert!(run_until(&mut h, |h| h.state().state.tips_open), "Help > Tips opens the Tips window");
    h.state_mut().state.tips_open = false;
    h.run();
    pick(&mut h, "Help", None, "Keyboard shortcuts");
    assert!(run_until(&mut h, |h| h.state().state.shortcuts_open), "Help > Keyboard shortcuts opens its window");
}

/// The kit Help button's User guide row opens the guide; in the browser
/// build the link is the page's own new tab, so the test reads it.
#[test]
fn the_help_button_user_guide_row_opens_the_guide() {
    let mut h = shell_harness();
    h.state_mut().state.browser_build = true;
    h.run();
    let before = tops(&h, Role::Button, "User guide");
    h.get_by_role_and_label(Role::Button, panes::HELP).click();
    pick_new(&mut h, Role::Button, "User guide", &before);
    let opened = |h: &H| {
        h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(open) if open.url == panes::HELP_URL))
    };
    assert!(run_until(&mut h, opened), "Help > User guide opens {}", panes::HELP_URL);
}

#[test]
fn the_file_menu_settings_row_opens_settings() {
    let mut h = shell_harness();
    h.run();
    pick(&mut h, "File", None, "Settings\u{2026}");
    assert!(run_until(&mut h, |h| h.state().state.settings.open), "File > Settings opens the window");
}

/// File > Quit uses the same dirty-document guard as the caption Close.
#[test]
fn the_file_menu_quit_asks_before_discarding() {
    let mut h = shell_harness();
    h.run();
    pick(&mut h, "File", None, "Quit");
    assert!(
        run_until(&mut h, |h| h.state().state.unsaved_prompt.is_some()),
        "Quit asks before it discards generated work"
    );
}

#[test]
fn the_ribbon_panels_door_keeps_setups_and_reset() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, "Panels").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "Panel setups...").click();
    assert!(run_until(&mut h, |h| h.state().state.panel_setups_open), "Panels > Panel setups opens the window");
    h.state_mut().state.panel_setups_open = false;
    h.state_mut().state.layout_request = Some(crate::state::LayoutRequest::Toggle(crate::state::Panel::AiChat));
    assert!(run_until(&mut h, |h| h.state().state.panels_open.get(crate::state::Panel::AiChat)), "the AI Chat pane opens");
    h.get_by_role_and_label(Role::Button, "Panels").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "Reset layout").click();
    assert!(
        run_until(&mut h, |h| !h.state().state.panels_open.get(crate::state::Panel::AiChat)),
        "Panels > Reset layout restores the default panes"
    );
}

/// The persistent Home button opens the Start page.
#[test]
fn the_home_button_opens_the_home_page() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(420.0, 768.0));
    h.run_steps(4);
    assert!(!crate::egui_app::home::is_open(&mut h.state_mut().state), "Home is closed at the start");
    h.get_by_role_and_label(Role::Button, crate::egui_app::home::HOME).click();
    assert!(run_until(&mut h, |h| h.state().state.home_page.is_some()), "Home opens the Start page");
}

#[test]
fn a_pick_of_the_theme_in_force_queues_nothing() {
    let mut h = shell_harness();
    h.run();
    let theme = camcraft_app::commands::theme_of(&h.state().state.session_prefs);
    let done = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, "Theme").click();
    assert!(run_until(&mut h, |h| h.query_by_role_and_label(Role::CheckBox, "Dark").is_some()));
    h.get_by_role_and_label(Role::CheckBox, "Dark").click();
    h.run_steps(3);
    assert_eq!(camcraft_app::commands::theme_of(&h.state().state.session_prefs), theme, "the theme stays");
    assert_eq!(h.state().state.history.done_len(), done, "no command ran");
}

/// The File popup closes when Help opens.
#[test]
fn opening_help_closes_the_file_popup() {
    let mut h = shell_harness();
    h.run();
    let before_quit = tops(&h, Role::Button, "Quit");
    let before_tips = tops(&h, Role::Button, "Tips");
    h.get_by_role_and_label(Role::Button, panes::FILE_MENU).click();
    assert!(
        run_until(&mut h, |h| tops(h, Role::Button, "Quit")
            .iter()
            .any(|top| !before_quit.contains(top))),
        "File opens"
    );
    h.get_by_role_and_label(Role::Button, panes::HELP).click();
    assert!(
        run_until(&mut h, |h| tops(h, Role::Button, "Tips")
            .iter()
            .any(|top| !before_tips.contains(top))),
        "Help opens"
    );
    assert_eq!(tops(&h, Role::Button, "Quit"), before_quit, "File closes");
}
