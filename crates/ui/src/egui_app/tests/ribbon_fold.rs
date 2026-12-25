//! #5499, flow slice 21: View > Panels > Ribbon folds the ribbon to the names
//! of its groups, each of which still opens its menu. The fold state is a
//! view preference: it is written to the per-user view file at once, and the
//! next run starts the way this one ended.
//! Gate map: covers ui::state_view, ui::egui_app::panes::ribbon_fold, app::view.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use std::path::PathBuf;

use camcraft_app::view::{self, ViewPrefs, FILE_NAME};
use egui::accesskit::Role;

use super::panes;
use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-ribbon-fold-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical folder")
}

#[test]
fn the_fold_state_survives_a_restart() {
    let file = temp_dir("restart").join(FILE_NAME);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.view_store = Some(file.clone());
    h.run();
    assert!(!h.state().state.ribbon_view.folded, "the ribbon starts open");
    super::menu_acts::pick_panel(&mut h, panes::RIBBON);
    h.run_steps(4);
    assert!(h.state().state.ribbon_view.folded);
    // A new run reads the file and starts folded.
    let mut second = State::new();
    second.load_view_from(&file);
    assert!(second.ribbon_view.folded, "the next run starts folded");
    // Open writes the choice back; the run after that starts open.
    h.get_by_role_and_label(Role::Button, panes::OPEN_NAME).click();
    h.run_steps(4);
    let mut third = State::new();
    third.load_view_from(&file);
    assert!(!third.ribbon_view.folded, "the next run starts open again");
}

#[test]
fn an_older_view_file_starts_open_and_the_flag_round_trips() {
    let dir = temp_dir("old");
    let file = dir.join(FILE_NAME);
    std::fs::write(&file, format!(r#"{{"format":"{}","view":{{"show_gizmo_names":false}}}}"#, view::FORMAT))
        .expect("write an older file");
    let mut s = State::new();
    s.load_view_from(&file);
    assert!(!s.ribbon_view.folded, "a file without the key reads open");
    view::save(&file, &ViewPrefs { ribbon_folded: true, ..ViewPrefs::default() }).expect("save");
    let mut t = State::new();
    t.load_view_from(&file);
    assert!(t.ribbon_view.folded);
    t.set_ribbon_folded(false);
    assert!(!view::load(&file).0.ribbon_folded, "set_ribbon_folded writes at once");
}

/// The folded ribbon: no buttons, the view gains their room, and the names
/// of the groups open the same menus. "Open ribbon" brings the row back.
#[test]
fn a_folded_ribbon_keeps_the_names_of_its_groups_and_their_menus() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run();
    let open_h = h.state().viewport_points[1];
    let groups: Vec<_> = super::ribbon_kit_row::drawn(&h).groups.iter().map(|g| (g.title, g.cmds.clone())).collect();
    super::menu_acts::pick_panel(&mut h, panes::RIBBON);
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Button, "Tools").is_none(), "the buttons are gone");
    let pal = theme::current();
    let row = panes::ribbon_panel_h(&pal, false) - panes::ribbon_panel_h(&pal, true);
    assert!(h.state().viewport_points[1] - open_h >= row - 1.0, "the view gains the row: {row}");
    for (title, cmds) in groups {
        h.get_by_role_and_label(Role::Button, &panes::group_name(title)).click();
        h.run_steps(2);
        let rows: Vec<_> = super::ribbon_kit_row::drop_rows(&h).into_iter().map(|(c, _)| c).collect();
        assert_eq!(rows, cmds, "the {title} menu");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
    h.get_by_role_and_label(Role::Button, &panes::group_name("2D")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "2D Pocket").click();
    h.run_steps(2);
    assert!(model::find_by_name(&h.state().state.world, "2D Pocket1").is_some(), "{}", h.state().state.status);
    h.get_by_role_and_label(Role::Button, panes::OPEN_NAME).click();
    h.run_steps(4);
    assert!(!h.state().state.ribbon_view.folded);
    h.get_by_role_and_label(Role::Button, "Tools");
    assert!((h.state().viewport_points[1] - open_h).abs() < 1.0, "the view gives the room back");
}

/// The fold stays through a machine change and a command from the search.
#[test]
fn the_fold_state_stays_for_the_session() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.ribbon_view.folded = true;
    h.run_steps(3);
    crate::machine_modes::set_machine_mode(&mut h.state_mut().state, camcraft_app::machine::Kind::Lathe);
    // #5489: the seed has operations, so the switch asks first.
    crate::machine_modes::resolve_machine_mode(&mut h.state_mut().state, true);
    h.run_steps(3);
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = "paths".to_owned();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().state.show_all_paths);
    assert!(h.state().state.ribbon_view.folded);
}
