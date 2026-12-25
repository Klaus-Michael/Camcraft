//! #7030: File is the only top-level menu. The former menu command index
//! remains available to command search and the ribbon.
//! Gate map: covers ui::egui_app::panes.
//! Provenance: our own tests over our own menus; no vendor material.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

type H = Harness<'static, ShellUi>;

fn button(h: &H, label: &str) -> bool {
    h.query_all_by_role_and_label(Role::Button, label).count() > 0
}

/// File remains the only top-level menu in the application bar.
#[test]
fn the_application_bar_has_only_the_file_menu() {
    let mut h = shell_harness();
    h.run_steps(3);
    assert!(button(&h, panes::FILE_MENU), "File stays in the title bar");
    for title in ["Edit", "View", "Operations", "Window", "Help"] {
        assert!(
            h.query_by_role_and_label(Role::Button, &format!("{title} menu")).is_none(),
            "{title} is not a top-level menu"
        );
    }
}

/// Each table row with a menu is on exactly one menu, and each command of
/// the menus (the operation doors and kinds too) is listed one time.
#[test]
fn every_command_in_the_table_appears_in_exactly_one_menu() {
    let mut seen: Vec<&str> = Vec::new();
    for m in panes::Menu::ALL {
        seen.extend(panes::menu_rows(m).iter().map(|r| r.id));
    }
    let listed: BTreeSet<&str> = seen.iter().copied().collect();
    assert_eq!(listed.len(), seen.len(), "a command is on two menus: {seen:?}");
    let table: BTreeSet<&str> = panes::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.id).collect();
    assert_eq!(listed, table, "a table command is on no menu");
    assert!(panes::TABLE.iter().all(|r| r.menu.is_some()), "each command of the table has a menu");
    assert!(panes::menu_rows(panes::Menu::Help).is_empty(), "Help lists no table command");
    for machine in crate::machine_modes::MACHINE_MODES.iter().map(|(k, _, _)| *k) {
        let cmds: Vec<String> = panes::menu_cmds(machine).into_iter().map(panes::id_of).collect();
        let once: BTreeSet<&String> = cmds.iter().collect();
        assert_eq!(once.len(), cmds.len(), "{}: a command is listed twice", machine.word());
    }
}

/// The removed View menu no longer duplicates the controls that remain in
/// command search and the ribbon.
#[test]
fn view_commands_stay_indexed_without_a_top_level_view_menu() {
    let mut h = shell_harness();
    h.run();
    assert!(
        h.query_by_role_and_label(Role::Button, "View menu").is_none(),
        "View is not painted in the bar"
    );
    assert!(
        panes::search_hits(&h.state().state, "toggle projection")
            .iter()
            .any(|hit| hit.path.starts_with("View")),
        "the old View command remains searchable"
    );
}

#[test]
fn menu_only_commands_keep_a_click_path_outside_the_old_menu_bar() {
    use super::super::{display_menu, tree_menu, viewport_toolbar};
    use crate::state::TreeMenuTarget;

    let mut h = shell_harness();
    h.run();
    let state = &h.state().state;
    let operation = TreeMenuTarget::Operation("Contour1".into());
    let operations = TreeMenuTarget::Operations;
    let has_line = |target: &TreeMenuTarget, label: &str| {
        tree_menu::lines(state, target)
            .iter()
            .any(|line| line.text == label && line.code.is_some())
    };
    let mut seen = 0;
    for row in panes::TABLE.iter().filter(|row| row.ribbon.is_none()) {
        match row.cmd {
            panes::Cmd::Settings | panes::Cmd::Quit => assert!(
                panes::menu_rows(panes::Menu::File).iter().any(|file| file.cmd == row.cmd),
                "{} stays in the File menu",
                row.id
            ),
            panes::Cmd::Copy => assert!(has_line(&operation, "Copy operation"), "{}", row.id),
            panes::Cmd::Paste => assert!(has_line(&operations, "Paste operation"), "{}", row.id),
            panes::Cmd::ApplyCutRecipe => assert!(
                has_line(&operations, "Apply Cut Recipe…"),
                "{}", row.id
            ),
            panes::Cmd::Projection => assert!(
                viewport_toolbar::CATALOGUE.iter().any(|&nav| {
                    nav == super::super::viewport_bar::Nav::Projection
                        && viewport_toolbar::cmd_of(nav) == Some(row.cmd)
                }),
                "{}", row.id
            ),
            panes::Cmd::Measure => assert_eq!(display_menu::MEASURE, row.label),
            panes::Cmd::Nav(nav) => assert!(
                viewport_toolbar::CATALOGUE.contains(&nav)
                    && viewport_toolbar::cmd_of(nav) == Some(row.cmd),
                "{} stays in the viewport toolbar catalogue",
                row.id
            ),
            other => panic!("menu-only command {other:?} has no click-path assertion"),
        }
        seen += 1;
    }
    assert!(seen > 0, "the menu-only command set is not empty");
}

#[test]
fn ribbon_panels_and_theme_keep_their_rows_without_the_top_level_view_menu() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, "Panels").click();
    h.run_steps(2);
    for row in ["Browser", "Properties", "AI Chat"] {
        assert!(h.query_by_role_and_label(Role::MenuItem, row).is_some(), "Panels row {row:?}");
    }
    for row in ["Panel setups...", "Reset layout"] {
        assert!(h.query_by_role_and_label(Role::MenuItem, row).is_some(), "Panels row {row:?}");
    }
    let viewport = h.get_by_role_and_label(Role::MenuItem, "Viewport");
    assert!(viewport.accesskit_node().is_disabled(), "the viewport row is inert");
    assert!(h.query_by_role_and_label(Role::MenuItem, "Machines").is_none(), "no Machines row");
    h.get_by_role_and_label(Role::MenuItem, "AI Chat").click();
    h.run_steps(3);
    assert!(h.state().state.panels_open.get(crate::state::Panel::AiChat), "Panels > AI Chat opens the pane");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Theme").click();
    assert!(super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::CheckBox, "Light").is_some()), "Theme shows");
    for row in ["Dark", "Light"] {
        assert!(h.query_by_role_and_label(Role::CheckBox, row).is_some(), "Theme row {row:?}");
    }
    assert!(button(&h, "Browse\u{2026}"), "Theme > Browse… opens a file pick");
    assert!(h.query_all_by_role(Role::CheckBox).count() >= 2 + camcraft_app::schema::ColorVision::ALL.len(), "the colour-vision modes");
    h.get_by_role_and_label(Role::CheckBox, "Light").click();
    h.run_steps(3);
    assert_eq!(
        camcraft_app::commands::theme_of(&h.state().state.session_prefs),
        camcraft_app::schema::ThemeRef::Named("light".to_owned()),
        "Theme > Light selects the light theme"
    );
}

/// #5964: View > Theme keeps the short list (the kit's themes are not
/// rows of it) and its "More themes…" row opens the Settings window, whose
/// theme list has every theme.
#[test]
fn settings_remains_reachable_without_the_view_menu() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, super::super::settings_drop::SETTINGS).click();
    h.run_steps(3);
    assert!(h.state().state.settings.open, "Settings opens its full theme list");
    assert!(h.query_by_role_and_label(Role::Button, "View menu").is_none());
}

/// The submenu rows follow the "…" rule too: Panel setups and Browse open a
/// dialog or a prompt, and no other row of the two submenus ends with it.
#[test]
fn submenu_rows_end_with_an_ellipsis_only_where_they_open_a_dialog() {
    assert_eq!(panes::dots("Panel setups..."), "Panel setups\u{2026}");
    assert_eq!(panes::dots("Browse..."), "Browse\u{2026}");
    assert_eq!(panes::dots("Reset layout"), "Reset layout");
    let h = shell_harness();
    let mut texts: Vec<String> = crate::egui_app::layout::ROWS.iter().map(|r| panes::dots(crate::egui_app::layout::row_label(*r))).collect();
    texts.extend(h.state().state.theme_options().iter().map(|(l, _)| panes::dots(l)));
    let dotted: Vec<&String> = texts.iter().filter(|t| t.ends_with('\u{2026}')).collect();
    assert_eq!(dotted, ["Panel setups\u{2026}", "Browse\u{2026}"], "the rows that end with the ellipsis");
    assert!(texts.iter().all(|t| !t.contains("...")), "no row ends with three dots: {texts:?}");
}

/// The old menu rows keep their decided order in the command index.
#[test]
fn operations_and_window_commands_keep_their_index_order() {
    let labels: Vec<&str> = panes::menu_rows(panes::Menu::Operation)
        .iter()
        .map(|row| row.menu_label.unwrap_or(row.label))
        .collect();
    assert!(labels.starts_with(&["Setups", "Stock", "Origin"]));
    assert!(
        panes::menu_rows(panes::Menu::Operation)
            .iter()
            .any(|row| row.cmd == super::super::panes::Cmd::Run)
    );
    assert!(labels.ends_with(&["Simulate", "Paths", "Deviate"]));
    assert_eq!(
        panes::menu_rows(panes::Menu::Window)
            .iter()
            .map(|row| row.label)
            .collect::<Vec<_>>(),
        ["Tools"]
    );
}

fn one_menu_remains_reachable_at(width: f32) {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(width, 768.0));
    h.run_steps(4);
    assert!(button(&h, panes::FILE_MENU), "File remains reachable at {width}");
    assert!(button(&h, super::super::home::HOME), "Home remains reachable at {width}");
}

/// The simplified bar keeps its two leading controls at narrow widths.
#[test]
fn the_narrow_bar_keeps_file_and_home() {
    one_menu_remains_reachable_at(700.0);
    one_menu_remains_reachable_at(420.0);
}
