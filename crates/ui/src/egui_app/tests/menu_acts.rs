//! #5959: each kind of kit menu row of the app bar runs what its command
//! runs: the rows of the File menu and of the Help button. The panels are
//! switched in the Panel setups window.
//! Gate map: covers ui::egui_app::panes (menu_rows, app_bar), ui::egui_app::panel_setups.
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
pub(super) fn pick(h: &mut H, title: &str, via: Option<&str>, row: &str) {
    let before_via = via.map(|v| tops(h, Role::Button, v)).unwrap_or_default();
    let before = tops(h, Role::Button, row);
    let title = if title == "Help" { panes::HELP.to_owned() } else { format!("{title} menu") };
    h.get_by_role_and_label(Role::Button, &title).click();
    if let Some(v) = via {
        pick_new(h, Role::Button, v, &before_via);
    }
    pick_new(h, Role::Button, row, &before);
}

/// Click the node `label` that is not a button of the ribbon: the names of
/// the operation kinds are always in the row, also while a list shows them.
pub(super) fn click_off_ribbon(h: &mut H, label: &str) {
    let row: Vec<egui::Rect> = super::ribbon_kit_row::drawn(h).cells.iter().map(|c| c.rect).collect();
    let in_row = |r: egui::Rect| row.iter().any(|c| (c.min - r.min).length() < 0.5 && (c.width() - r.width()).abs() < 0.5);
    let shows = |h: &H| h.query_all_by_label(label).any(|n| !in_row(n.rect()));
    assert!(run_until(h, shows), "{label:?} shows outside the ribbon");
    if let Some(n) = h.query_all_by_label(label).find(|n| !in_row(n.rect())) {
        n.click();
    }
}

/// Open the flyout `via` of the bar menu `title`, and wait for its row `row`
/// of `role`.
pub(super) fn open_flyout(h: &mut H, title: &str, via: &str, (role, row): (Role, &str)) {
    let before = tops(h, Role::Button, via);
    h.get_by_role_and_label(Role::Button, &format!("{title} menu")).click();
    pick_new(h, Role::Button, via, &before);
    assert!(run_until(h, |h| h.query_by_role_and_label(role, row).is_some()), "{title} > {via} shows {row:?}");
}

/// Switch the panel `row` in the Panel setups window, as the user does.
pub(super) fn pick_panel(h: &mut H, row: &str) {
    in_panel_setups(h, |h| h.get_by_role_and_label(Role::CheckBox, row).click());
}

/// Open the Panel setups window, do `act` in it, and close it.
pub(super) fn in_panel_setups(h: &mut H, act: impl FnOnce(&mut H)) {
    h.state_mut().state.panel_setups_open = true;
    h.run_steps(4);
    act(h);
    h.run_steps(3);
    h.state_mut().state.panel_setups_open = false;
    h.run_steps(2);
}

#[test]
fn the_help_rows_open_tips_the_shortcuts_and_the_about_page() {
    let mut h = shell_harness();
    h.run();
    pick(&mut h, "Help", None, "Tips");
    assert!(run_until(&mut h, |h| h.state().state.tips_open), "Help > Tips opens the Tips window");
    h.state_mut().state.tips_open = false;
    h.run();
    pick(&mut h, "Help", None, "Keyboard shortcuts");
    assert!(run_until(&mut h, |h| h.state().state.shortcuts_open), "Help > Keyboard shortcuts opens its window");
    h.state_mut().state.shortcuts_open = false;
    h.run();
    pick(&mut h, "Help", None, panes::ABOUT);
    assert!(run_until(&mut h, |h| h.query_by_label("Source commit").is_some()), "Help > About CamCraft opens the About page");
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
