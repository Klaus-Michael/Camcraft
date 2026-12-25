//! The application bar with File only (#7030): each command
//! that the menus Edit, View, Operations, Window and Help list has another way in,
//! so none is lost when the menus are out of the bar.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::panel_setups.
//! Provenance: our own tests over our own shell; no vendor material.

use egui::accesskit::Role;

use super::*;
use crate::egui_app::layout::{self, ViewRow};
use crate::state::Panel;

type H = Harness<'static, ShellUi>;

/// The seeded shell.
fn file_only() -> H {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

fn button(h: &H, label: &str) -> bool {
    h.query_by_role_and_label(Role::Button, label).is_some()
}

/// The command search finds each row of the command table and each operation kind by
/// its name, also a multi-axis kind that the row leaves out.
#[test]
fn the_search_finds_each_command_of_the_old_menus() {
    let h = file_only();
    let st = &h.state().state;
    let mut lost = Vec::new();
    let old = panes::TABLE.iter().filter(|r| r.menu.is_some_and(|m| m != panes::Menu::File));
    // The menu Operations lists the kinds of the active setup's machine.
    let kinds = camcraft_app::operation::KindInfo::ALL.iter().enumerate().filter(|(_, k)| k.admits(camcraft_app::machine::Kind::Mill)).map(|(i, k)| (k.label, Cmd::Create(i)));
    for (name, cmd) in old.map(|r| (r.label, r.cmd)).chain(kinds) {
        let found = panes::search_hits(st, name).into_iter().find(|x| x.field.is_none() && x.cmd == cmd);
        match found {
            Some(hit) => assert!(!hit.path.starts_with("View ›") && !hit.path.starts_with("Edit ›"), "{name}: a path to a menu that is not there: {}", hit.path),
            None => lost.push(name),
        }
    }
    assert!(lost.is_empty(), "no way in without the menus: {lost:?}");
}

/// View > Panels: "Panels" in the search opens the Panel setups window, which has a
/// check row for each panel and for the ribbon, the saved setups and the reset.
#[test]
fn the_panel_setups_window_has_the_switches() {
    let mut h = file_only();
    let hit = panes::search_hits(&h.state().state, "Panels").into_iter().find(|x| x.cmd == Cmd::View).expect("a result");
    assert!(panes::search_run(&mut h.state_mut().state, &hit));
    h.run_steps(4);
    for graph in [false, true] {
        h.state_mut().state.debug_op_graph = graph;
        h.run_steps(2);
        for row in layout::ROWS.into_iter().filter(|r| matches!(r, ViewRow::Panel(_))) {
            let shown = h.query_by_role_and_label(Role::CheckBox, layout::row_label(row)).is_some();
            assert_eq!(shown, layout::listed(row, graph), "{}", layout::row_label(row));
        }
    }
    let open = h.state().state.panels_open.get(Panel::AiChat);
    h.get_by_role_and_label(Role::CheckBox, "AI Chat").click();
    h.run_steps(4);
    assert_ne!(h.state().state.panels_open.get(Panel::AiChat), open, "the row switches the panel");
    for folded in [true, false] {
        h.get_by_role_and_label(Role::CheckBox, panes::RIBBON).click();
        h.run_steps(4);
        assert_eq!(h.state().state.ribbon_view.folded, folded, "the row folds the ribbon and opens it");
    }
    assert!(button(&h, "Reset to default") && h.state().state.panel_setups_open, "the window stays open");
}

/// View > Theme is in Settings, and Help is the Help button.
#[test]
fn the_theme_is_in_settings_and_help_has_its_button() {
    let mut h = file_only();
    let st = &h.state().state;
    let all: Vec<String> = st.theme_options().into_iter().map(|(label, _)| label).collect();
    for (label, _) in st.theme_door_options() {
        assert!(all.contains(&label), "{label} is not in the list of Settings");
    }
    crate::egui_app::settings_window::open_at(&mut h.state_mut().state, crate::egui_app::settings_window::Section::Appearance);
    h.run_steps(4);
    h.get_by_role_and_label(Role::ComboBox, crate::egui_app::settings_window::COLOR_VISION).click();
    h.run_steps(4);
    for mode in camcraft_app::schema::ColorVision::ALL {
        assert!(h.query_all_by_label(mode.label()).next().is_some(), "{} is in Settings", mode.label());
    }
    let mut h = file_only();
    h.get_by_role_and_label(Role::Button, panes::HELP).click();
    h.run_steps(3);
    for row in ["Tips", "Keyboard shortcuts", "User guide", panes::ABOUT] {
        assert!(button(&h, row), "{row} is under the Help button");
    }
}
