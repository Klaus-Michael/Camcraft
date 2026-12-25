//! #6570: the second action of the machine library: what the window says when
//! the default machine's file is deleted or edited while it is open, after
//! undo and redo of a machine change, and with two setups that hold different
//! machines. A new setup reads the file when it is made, never an old copy.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window (marks, rows, state words).

use camcraft_app::machine::library::MachineEntry;
use camcraft_app::setup_mount;

use super::super::super::machines_edit::{act, user_dir};
use super::*;

fn count(h: &H) -> String {
    h.state().state.machines_pane.rows.view().count.clone()
}

/// The first row with `id`: (in use, state word).
fn row_of(h: &H, id: &str) -> Option<(bool, String)> {
    let v = h.state().state.machines_pane.rows.view();
    v.groups.iter().flat_map(|g| &g.rows).find(|r| r.id == id).map(|r| (r.in_use, r.cells[4].clone()))
}

fn text_of(model: &str) -> String {
    camcraft_app::posting::builtin_machine_text(model).expect("shipped").to_owned()
}

fn own_path(h: &H, setup: &str) -> Option<String> {
    setup_mount::own_machine(&h.state().state.world, Some(setup)).map(|m| m.path)
}

fn new_setup(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(5);
}

/// The default is a file of the user's folder. Deleted while the window is
/// open: the count line says "default missing", a new setup is made without a
/// machine. Edited to another machine: the next new setup takes what the file
/// holds now. The setups that exist keep their machine in both cases.
#[test]
fn a_default_file_deleted_or_edited_while_the_window_is_open_is_said_and_never_cached() {
    let dir = user_dir("second_default");
    let file = dir.join("shop.mch");
    std::fs::write(&file, text_of("Lathe")).expect("write");
    let id = MachineEntry::from_file(&file).source.mount_path();
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    act(&mut h, "Refresh");
    assert!(row_of(&h, &id).is_some(), "the file is a row");
    h.state_mut().state.session_prefs.library.default_machine = Some(id.clone());
    h.run_steps(3);
    assert_eq!(row_of(&h, &id).map(|r| r.1).as_deref(), Some("default"));
    assert!(!count(&h).ends_with("default missing"), "{}", count(&h));
    std::fs::remove_file(&file).expect("remove");
    act(&mut h, "Refresh");
    assert!(count(&h).ends_with("default missing"), "{}", count(&h));
    assert!(row_of(&h, &id).is_none(), "the row is gone");
    new_setup(&mut h);
    assert_eq!(own_path(&h, "Setup2"), None, "no machine: the file is not there");

    std::fs::write(&file, text_of("Lathe")).expect("write");
    act(&mut h, "Refresh");
    assert!(!count(&h).ends_with("default missing"), "back again: {}", count(&h));
    new_setup(&mut h);
    assert_eq!(own_path(&h, "Setup3").as_deref(), Some(id.as_str()), "a new setup takes the default");
    assert_eq!(own_path(&h, "Setup1"), None, "the setups that exist keep what they had");
    assert_eq!(own_path(&h, "Setup2"), None);

    std::fs::write(&file, text_of("Haas DM-1")).expect("write");
    act(&mut h, "Refresh");
    new_setup(&mut h);
    let kind = |s: &str| camcraft_app::machine::of_setup(&h.state().state.world, Some(s)).1.map(|m| m.kind);
    assert_eq!(own_path(&h, "Setup4").as_deref(), Some(id.as_str()));
    assert_ne!(kind("Setup4"), kind("Setup3"), "Setup4 holds the edited file, Setup3 the one it was made from");

    std::fs::write(&file, "{").expect("write");
    act(&mut h, "Refresh");
    new_setup(&mut h);
    assert_eq!(own_path(&h, "Setup5"), None, "a default that fails validation makes no machine");
    assert!(own_path(&h, "Setup4").is_some(), "and takes none away");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A machine change is one undo step and one redo step, and the library's
/// "in use" word follows both; a default mark is no part of the history.
#[test]
fn undo_and_redo_of_a_machine_change_move_the_in_use_word_and_not_the_default() {
    let mut h = library_page();
    let id = |h: &H, n: &str| h.state().state.machines_pane.list.as_ref().expect("list").iter().find(|e| e.name == n).map(|e| e.source.mount_path()).expect("shipped");
    let haas = id(&h, "Haas DM-1");
    h.state_mut().state.session_prefs.library.default_machine = Some(haas.clone());
    for (cmd, in_use) in [(None, false), (Some(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Haas DM-1"))), true), (Some(CommandKind::Undo), false), (Some(CommandKind::Redo), true)] {
        if let Some(c) = cmd {
            h.state_mut().state.pending.push_back(c);
        }
        h.run_steps(4);
        assert_eq!(row_of(&h, &haas).map(|r| r.0), Some(in_use), "in use: {in_use}");
        assert_eq!(h.state().state.session_prefs.library.default_machine.as_deref(), Some(haas.as_str()), "the mark stays");
    }
    assert_eq!(row_of(&h, &haas).map(|r| r.1).as_deref(), Some("in use"), "in use shows before default");
}

/// Two setups with two machines: the word follows the active setup.
#[test]
fn two_setups_with_two_machines_show_in_use_for_the_active_one_only() {
    let mut h = library_page();
    let id = |h: &H, n: &str| h.state().state.machines_pane.list.as_ref().expect("list").iter().find(|e| e.name == n).map(|e| e.source.mount_path()).expect("shipped");
    let (haas, lathe) = (id(&h, "Haas DM-1"), id(&h, "Lathe"));
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Haas DM-1")));
    h.run_steps(4);
    new_setup(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(5);
    assert_eq!(row_of(&h, &lathe).map(|r| r.0), Some(true));
    assert_eq!(row_of(&h, &haas).map(|r| r.0), Some(false), "Setup1's machine is not the active one's");
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
    h.run_steps(5);
    assert_eq!(row_of(&h, &haas).map(|r| r.0), Some(true));
    assert_eq!(row_of(&h, &lathe).map(|r| r.0), Some(false));
}

/// Narrow: the library page at 1024 x 640 keeps the table, the detail card
/// and each footer action inside the screen.
#[test]
fn the_library_page_keeps_its_actions_in_reach_at_1024_by_640() {
    let h = library_at(Vec2::new(1024.0, 640.0), None);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1024.0, 640.0));
    for label in ["Refresh", "Set as default"] {
        let r = h.get_by_role_and_label(Role::Button, label).rect();
        assert!(screen.contains_rect(r), "{label} at {r:?} leaves the screen");
    }
}

/// Dark and light: the star of the selected, starred row reads against the
/// row's fill (3:1, the tier of a graphic). It was a pale grey on the light
/// row when it took the kit's palette pick.
#[test]
fn a_starred_selected_row_keeps_its_star_readable_in_both_themes() {
    let _gpu = crate::headless_gpu::gpu_guard();
    for theme in ["dark", "light"] {
        let mut h = library_page();
        camcraft_app::commands::theme_set(&mut h.state_mut().state.session_prefs, &camcraft_app::schema::ThemeRef::Named(theme.to_owned()));
        let id = row_id(&h, "Haas DM-1");
        h.state_mut().state.session_prefs.library.toggle_machine(&id);
        let at = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().position(|e| e.name == "Haas DM-1"));
        h.state_mut().state.machines_pane.selected = at;
        h.state_mut().state.machines_pane.reveal = at;
        h.run_steps(10);
        let row = h.get_by_label(&label_of(&h, "Haas DM-1")).rect();
        let img = h.render().expect("render");
        let c = egui::pos2(row.left() + 22.0, row.center().y);
        let px = |x: f32, y: f32| {
            let p = img.get_pixel(x as u32, y as u32);
            egui::Color32::from_rgb(p[0], p[1], p[2])
        };
        let fill = px(c.x - 14.0, c.y);
        let mut worst = 1.0_f64;
        let mut best = 1.0_f64;
        for dy in -7..=7 {
            for dx in -7..=7 {
                let r = crate::egui_app::contrast::ratio(px(c.x + dx as f32, c.y + dy as f32), fill);
                best = best.max(r);
                worst = worst.min(r);
            }
        }
        assert!(best >= 3.0, "{theme}: the star's ink reads {best:.2}:1 on {fill:?}");
        let _ = worst;
    }
}

fn row_id(h: &H, name: &str) -> String {
    h.state().state.machines_pane.list.as_ref().expect("list").iter().find(|e| e.name == name).map(|e| e.source.mount_path()).expect("shipped")
}
