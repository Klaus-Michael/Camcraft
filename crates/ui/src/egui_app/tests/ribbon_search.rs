//! #5499 (UI revD slice 7a): the command search in the application bar.
//! Gate map: covers ui::egui_app::panes::ribbon_search, ui::egui_app::panes::ribbon_search_ui.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::panes::Cmd;
use super::*;

fn shell() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run();
    h
}

fn search_for(h: &mut Harness<'static, ShellUi>, text: &str) {
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = text.to_owned();
    h.run_steps(3);
}

#[test]
fn search_finds_a_command_that_is_not_in_the_row_and_runs_it() {
    let mut h = shell();
    assert!(h.query_by_role_and_label(Role::Button, "Paths").is_none(), "Paths is not in the row");
    let found = panes::search_hits(&h.state().state, "paths");
    assert_eq!(found.first().map(|x| x.cmd), Some(Cmd::Paths), "{found:?}");
    assert!(found[0].live);
    assert!(found[0].path.starts_with("Operations"), "the row names its place: {}", found[0].path);
    let pocket = panes::search_hits(&h.state().state, "pocket").into_iter().find(|x| x.name == "Pocket").expect("Pocket");
    assert_eq!(pocket.path, "Ribbon › 2D", "a kind names its group");
    // By keyword (the group's word) and by name, the type-ahead list.
    assert!(panes::search_hits(&h.state().state, "contour").iter().any(|x| x.name == "Contour"));
    assert!(panes::search_hits(&h.state().state, "drill").iter().any(|x| matches!(x.cmd, Cmd::Create(_))));
    assert!(panes::search_hits(&h.state().state, "   ").is_empty());
    // A click on the row runs the command of the button.
    assert!(!h.state().state.show_all_paths);
    search_for(&mut h, "paths");
    h.get_by_role_and_label(Role::Button, "Paths").click();
    h.run_steps(3);
    assert!(h.state().state.show_all_paths, "the click ran Paths");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the field is cleared after a run");
    assert!(!h.state().state.ribbon_view.search_open);
    // Enter runs the highlighted row.
    search_for(&mut h, "paths");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!h.state().state.show_all_paths, "Enter ran Paths again");
}

#[test]
fn the_search_lists_menu_only_commands_of_the_command_table_and_runs_them() {
    let mut h = shell();
    // Settings has a File menu row and no ribbon cell: found by name, by
    // its menu path, and by the menu's word.
    for q in ["settings", "file settings", "file"] {
        let found = panes::search_hits(&h.state().state, q);
        assert!(found.iter().any(|x| x.cmd == Cmd::Settings), "{q}: {found:?}");
    }
    let found = panes::search_hits(&h.state().state, "settings");
    let hit = found.iter().find(|x| x.cmd == Cmd::Settings).expect("Settings is listed");
    assert!(hit.path.starts_with("File"), "the row names its menu path: {}", hit.path);
    assert!(hit.live);
    assert!(!h.state().state.settings.open);
    search_for(&mut h, "settings");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().state.settings.open, "Enter ran Settings through the same dispatch");
    // The other menu-only rows are listed too; a disabled one shows its reason.
    for (q, cmd) in [("quit", Cmd::Quit), ("paste", Cmd::Paste), ("copy", Cmd::Copy), ("projection", Cmd::Projection)] {
        let found = panes::search_hits(&h.state().state, q);
        assert!(found.iter().any(|x| x.cmd == cmd), "{q}: {found:?}");
    }
    let paste = panes::search_hits(&h.state().state, "paste").into_iter().find(|x| x.cmd == Cmd::Paste).unwrap();
    assert!(!paste.live && paste.why.is_some(), "Paste with an empty clipboard says why: {paste:?}");
}

#[test]
fn a_disabled_command_cannot_run_from_search() {
    let mut h = shell();
    let found = panes::search_hits(&h.state().state, "redo");
    let redo = found.iter().find(|x| x.cmd == Cmd::Redo).expect("Redo is found");
    assert!(!redo.live);
    assert_eq!(redo.why.as_deref(), Some("Nothing to redo"));
    search_for(&mut h, "redo");
    // The row carries the reason.
    let rows: Vec<_> = h
        .get_all_by_role_and_label(Role::Button, "Redo")
        .filter(|n| n.accesskit_node().description().is_some_and(|d| d.contains("Nothing to redo")))
        .collect();
    assert!(!rows.is_empty(), "the search lists Redo with its reason");
    assert!(rows.iter().all(|r| r.accesskit_node().is_disabled()), "the row is listed disabled");
    let undo_before = h.state().state.history.can_undo();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.can_undo(), undo_before);
    assert!(h.state().state.status.contains("Nothing to redo"), "the status says why: {}", h.state().state.status);
    assert!(!panes::search_run(&mut h.state_mut().state, redo), "the run refuses");
}

#[test]
fn s_focuses_search_and_does_not_fire_while_typing_in_another_field() {
    let mut h = shell();
    assert!(!h.state().state.ribbon_view.search_open);
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.search_open, "S opens the search");
    assert!(h.ctx.memory(|m| m.focused().is_some()), "and puts the focus in the field");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the S itself is not typed");
    // Esc clears and closes.
    h.state_mut().state.ribbon_view.search = "abc".to_owned();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_view.search_open);
    assert!(h.state().state.ribbon_view.search.is_empty());
    // While another text field has the focus, S is a letter for that field.
    let mut h = Harness::builder()
        .with_size(Vec2::new(400.0, 200.0))
        .build_ui_state(
            |ui, (sh, text): &mut (ShellUi, String)| {
                let field = ui.add(egui::TextEdit::singleline(text));
                ui.ctx().accesskit_node_builder(field.id, |b| b.set_label("Other field"));
                panes::take_search_key(ui, &mut sh.state);
            },
            (ShellUi::seeded(), String::new()),
        );
    h.run();
    h.get_by_role(Role::TextInput).click();
    h.run_steps(2);
    h.get_by_role(Role::TextInput).type_text("s");
    h.run_steps(2);
    assert_eq!(h.state().1, "s", "the letter went to the field");
    assert!(!h.state().0.state.ribbon_view.search_open, "S did not open the search while typing");
}

/// Flow slice 26: the search field stands in the application bar, above the
/// ribbon; its list at the right edge stays in the window.
#[test]
fn the_search_stands_in_the_application_bar_above_the_ribbon() {
    for (w, hgt) in [(1366.0, 768.0), (1024.0, 640.0)] {
        let mut h = Harness::builder().with_size(Vec2::new(w, hgt)).build_ui_state(frame, ShellUi::seeded());
        h.run();
        let hint = super::structural::painted(&h).into_iter().find(|(t, _)| t == "Search commands").map(|(_, p)| p).expect("the hint stands in the field");
        let setup = h.get_by_role_and_label(Role::Button, "Setup").rect();
        assert!(hint.y < setup.top(), "{w}: the field is above the ribbon ({hint:?})");
        search_for(&mut h, "p");
        let row = h.get_all_by_role(Role::Button).find(|b| b.accesskit_node().description().is_some_and(|d| d.contains('›')));
        if let Some(r) = row {
            let r = r.rect();
            assert!(r.right() <= w + 0.5 && r.left() >= 0.0, "{w}: the list row is inside the window: {r:?}");
        }
    }
}

#[test]
fn s_opens_the_search_after_a_click_on_a_ribbon_button() {
    let mut h = shell();
    h.get_by_role_and_label(Role::Button, "Setup").click();
    h.run_steps(3);
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.search_open, "S opens the search");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the S itself is not typed");
}

// #6443: the field rows of the open operation, through the real search.
mod op_field_search;
