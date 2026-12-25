//! #6570: the favourites and the default of the machine library through the
//! real shell: a star is a line of the preferences file, not a command; the
//! Favourites segment shows the starred ones; "Set as default" marks one.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window (marks, actions).

use super::*;
use crate::egui_app::machines_window::marks::{ADD, REMOVE};

fn library_prefs(h: &H) -> camcraft_app::prefs::LibraryPrefs {
    h.state().state.session_prefs.library.clone()
}

/// A page that writes its preferences into a folder of its own.
fn with_store(tag: &str) -> (H, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("camcraft-marks-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let store = dir.join(camcraft_app::prefs::FILE_NAME);
    let mut h = undrained();
    h.state_mut().state.load_prefs_from(store.clone());
    (h, store)
}

fn id_of(h: &H, name: &str) -> String {
    let list = h.state().state.machines_pane.list.as_ref().expect("catalogue");
    list.iter().find(|e| e.name == name).map(|e| e.source.mount_path()).expect("shipped")
}

/// The commands that the click queued: none (this shell keeps its queue).
fn untouched(h: &H) -> bool {
    h.state().state.pending.is_empty()
}

#[test]
fn a_star_click_writes_the_preferences_and_queues_no_command() {
    let (mut h, store) = with_store("star");
    let label = label_of(&h, "Haas DM-1");
    h.get_by_label(&label).scroll_to_me();
    h.run_steps(10);
    let row = h.get_by_label(&label).rect();
    click_steps(&mut h, egui::pos2(row.left() + 22.0, row.center().y));
    let id = id_of(&h, "Haas DM-1");
    assert_eq!(library_prefs(&h).favorite_machines, std::slice::from_ref(&id), "the star is in the session");
    assert_eq!(camcraft_app::prefs::load(&store).0.library.favorite_machines, [id], "and in the file");
    assert!(untouched(&h), "a star is not a command");
    assert_eq!(selected(&h).as_deref(), Some("Lathe"), "a click on the star does not pick the row");
    click_steps(&mut h, egui::pos2(row.left() + 22.0, row.center().y));
    assert!(library_prefs(&h).favorite_machines.is_empty(), "the second click takes it off");
    let _ = std::fs::remove_dir_all(store.parent().expect("dir"));
}

#[test]
fn the_favourites_segment_shows_the_starred_machines_only() {
    let (mut h, store) = with_store("segment");
    let id = id_of(&h, "Haas DM-1");
    h.state_mut().state.session_prefs.library.toggle_machine(&id);
    let at = h.get_by_label("Favourites").rect().center();
    click_steps(&mut h, at);
    assert_eq!(h.state().state.machines_pane.browse.source, crate::egui_app::machines_window::rows::FAVOURITES);
    let view = h.state().state.machines_pane.rows.view();
    let names: Vec<&str> = view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[0].as_str())).collect();
    assert_eq!(names, ["Haas DM-1"]);
    assert_eq!(view.count, "1 of ".to_owned() + &h.state().state.machines_pane.list.as_ref().expect("list").len().to_string() + " machines");
    let _ = std::fs::remove_dir_all(store.parent().expect("dir"));
}

#[test]
fn the_detail_card_stars_by_button_and_the_default_is_a_mark_not_a_command() {
    let (mut h, store) = with_store("default");
    click_machine(&mut h, "Haas DM-1");
    let id = id_of(&h, "Haas DM-1");
    act(&mut h, ADD);
    assert!(library_prefs(&h).machine_is_favorite(&id));
    assert!(h.query_by_role_and_label(Role::Button, REMOVE).is_some(), "the button now offers the way back");
    assert!(!off(&h, "Use for Setup2"), "the primary action is untouched");
    act(&mut h, "Set as default");
    assert_eq!(library_prefs(&h).default_machine.as_deref(), Some(id.as_str()));
    assert!(off(&h, "Set as default"), "it is the default already: the button waits");
    assert!(untouched(&h), "no setup changed, no command ran");
    assert_eq!(camcraft_app::prefs::load(&store).0.library.default_machine.as_deref(), Some(id.as_str()));
    let view = h.state().state.machines_pane.rows.view();
    let word = view.groups.iter().flat_map(|g| &g.rows).find(|r| r.cells[0] == "Haas DM-1").map(|r| r.cells[4].clone());
    assert_eq!(word.as_deref(), Some("default"));
    h.state_mut().state.session_prefs.library.default_machine = Some("gone.mch".into());
    h.run_steps(3);
    assert!(h.state().state.machines_pane.rows.view().count.ends_with("default missing"), "a default that names nothing is said");
    let _ = std::fs::remove_dir_all(store.parent().expect("dir"));
}
