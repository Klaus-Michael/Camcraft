//! #7699: the source filter that the Library page of the Machines window
//! starts on - "Favourites" when a machine is starred, "All" when none is -
//! the star that a machine file of the user gets when it is added, the
//! one-time migration of the files that were already there, and the machine
//! that a setup uses, which no filter hides (UI owner's decision, 19 Dec).
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;
use camcraft_app::machine::library::MachineEntry;
use crate::egui_app::machines_window::rows::{ALL, FAVOURITES, MY_MACHINES, NAME, STATE};

/// A machine file of `model`, as a shop's own file reads.
fn mill(model: &str) -> String {
    format!(
        r#"{{ "general": {{ "model": "{model}", "kind": "mill" }}, "kinematics": {{ "default": {{ "units": {{ "length": "mm" }}, "parts": [
        {{ "name": "X", "type": "linear" }}, {{ "name": "Y", "type": "linear" }}, {{ "name": "Z", "type": "linear" }} ] }} }} }}"#
    )
}

/// The names of the rows that the page draws now, group by group.
fn drawn(h: &H) -> Vec<String> {
    let view = h.state().state.machines_pane.rows.view();
    view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[NAME].clone())).collect()
}

/// The place of the shipped machine `name` in the catalogue.
fn shipped_at(h: &H, name: &str) -> usize {
    let list = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read");
    list.iter().position(|e| e.name == name && matches!(e.source, MachineSource::Builtin(_))).unwrap_or_else(|| panic!("{name} is shipped"))
}

/// The state word of the row at `index`, as the page draws it (`None`: no row).
fn state_at(h: &H, index: usize) -> Option<String> {
    h.state().state.machines_pane.rows.view().row(index).map(|(_, r)| r.cells[STATE].clone())
}

/// A shop with a machine file of its own: the migration stars it on the first
/// read, so the page opens on "Favourites", shows that machine, and leaves out
/// a shipped machine that no setup uses.
#[test]
fn the_page_opens_on_favourites_when_a_machine_is_starred() {
    let dir = user_dir("library_start_mine");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    let p = &h.state().state.machines_pane;
    assert_eq!(p.browse.source, FAVOURITES, "the page opens on Favourites");
    let list = p.list.as_ref().expect("the catalogue was read");
    let used = &p.used.mounted;
    let shown: Vec<&MachineEntry> = p.rows.view().groups.iter().flat_map(|g| g.rows.iter()).map(|r| &list[r.index]).collect();
    let kept: Vec<&str> = shown.iter().map(|e| e.name.as_str()).collect();
    assert!(kept.contains(&"SHOP M"), "the user's own machine shows: {kept:?}");
    assert!(shown.len() < list.len(), "the filter leaves the shipped machines out: {kept:?}");
    let foreign: Vec<&str> = shown.iter().filter(|e| matches!(e.source, MachineSource::Builtin(_)) && e.source.mount_path() != *used).map(|e| e.name.as_str()).collect();
    assert!(foreign.is_empty(), "no shipped machine but the one in use: {foreign:?}");
    let count = p.rows.view().count.clone();
    assert!(count.starts_with(&format!("{} of {} machines", shown.len(), list.len())), "the line says a source filter is on: {count}");
    click_machine(&mut h, "SHOP M");
    assert_eq!(selected(&h).as_deref(), Some("SHOP M"), "the page acts on the machine it shows");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No starred machine: the page opens on "All", so it is not an empty page,
/// and every machine of the catalogue has its row.
#[test]
fn the_page_opens_on_all_without_a_starred_machine() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    assert_eq!(h.state().state.machines_pane.browse.source, ALL, "no star: every machine");
    let names = drawn(&h);
    let list = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read");
    assert_eq!(names.len(), list.len(), "every machine shows: {names:?}");
    let count = h.state().state.machines_pane.rows.view().count.clone();
    assert!(count.starts_with(&format!("{} machines", list.len())), "the line says no filter is on: {count}");
    click_machine(&mut h, "Haas DM-1");
    assert_eq!(selected(&h).as_deref(), Some("Haas DM-1"));
}

/// The setup uses a shipped machine that is not starred, and a machine file
/// of the user is: the page opens on "Favourites", and the machine in use keeps
/// its row, its state word and the selection, so a filter never loses the
/// setup's machine.
#[test]
fn a_machine_in_use_that_is_not_starred_keeps_its_row_under_favourites() {
    let dir = user_dir("library_start_shipped");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    close_window(&mut h);
    h.state_mut().state.machines_pane.selected = None;
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "status: {}", h.state().state.status);
    open_window(&mut h, "Setup1");
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    h.run_steps(30);
    assert_eq!(h.state().state.machines_pane.browse.source, FAVOURITES, "the page opens on Favourites");
    assert!(!h.state().state.session_prefs.library.machine_is_favorite(&camcraft_app::posting::builtin_path("Lathe")), "the machine in use is not starred");
    let names = drawn(&h);
    assert!(names.contains(&"Lathe".to_owned()) && names.contains(&"SHOP M".to_owned()), "the machine in use and the user's own: {names:?}");
    let at = shipped_at(&h, "Lathe");
    assert_eq!(state_at(&h, at).as_deref(), Some("in use"));
    assert_eq!(selected(&h).as_deref(), Some("Lathe"), "the setup's machine is still the selection");
    let label = row_label(&h.state().state.machines_pane.list.clone().expect("the catalogue was read")[at]);
    let row = h.get_by_label(&label).rect();
    let head = h.get_by_role_and_label(Role::Button, "Name").rect();
    let count = h.get_by_label(&h.state().state.machines_pane.rows.view().count).rect();
    assert!(row.top() >= head.bottom() && row.bottom() <= count.top(), "the row is drawn between {head:?} and {count:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A user's file under "My machines" is an ordinary row of "All" and of its
/// source, with a star; "My machines" lists the added files, not the stars.
#[test]
fn my_machines_lists_the_added_files_and_a_star_is_a_plain_row_mark() {
    let dir = user_dir("library_start_my_machines");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    act(&mut h, "My machines");
    assert_eq!(h.state().state.machines_pane.browse.source, MY_MACHINES);
    assert_eq!(drawn(&h).iter().filter(|n| *n == "SHOP M").count(), 1);
    assert!(drawn(&h).len() <= 2, "the files of the user, and the machine in use: {:?}", drawn(&h));
    act(&mut h, "All");
    let names = drawn(&h);
    assert!(names.contains(&"SHOP M".to_owned()) && names.contains(&"Haas DM-1".to_owned()), "an ordinary row of All: {names:?}");
    let row = h.state().state.machines_pane.rows.view();
    assert!(row.groups.iter().flat_map(|g| &g.rows).any(|r| r.cells[NAME] == "SHOP M" && r.favorite), "starred by default");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The migration stars the user's files once. An unstar is kept: a second
/// read of the catalogue (a refresh, a reopened window) stars nothing again.
#[test]
fn the_migration_stars_old_files_once_and_an_unstar_stays() {
    let dir = user_dir("library_start_migrate");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    let id = dir.join("shop.mch").display().to_string();
    let l = &h.state().state.session_prefs.library;
    assert!(l.machine_stars_seeded && l.machine_is_favorite(&id), "first load: the old file is starred and the run is recorded");
    h.state_mut().state.session_prefs.library.toggle_machine(&id);
    h.state_mut().state.machines_pane.list = None;
    h.run_steps(5);
    let l = &h.state().state.session_prefs.library;
    assert!(!l.machine_is_favorite(&id), "the catalogue was read again and the unstar stays: {:?}", l.favorite_machines);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that the user adds is starred: saved as a copy in the editor, and
/// kept from disk for the session (a drop, a pick). Adding the same file
/// again leaves the user's unstar alone.
#[test]
fn an_added_machine_file_is_starred() {
    let dir = user_dir("library_start_added");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    assert!(h.state().state.session_prefs.library.favorite_machines.is_empty(), "nothing is starred before");
    act(&mut h, "All");
    open_groups(&mut h);
    h.run_steps(5);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    act(&mut h, "Save machine as...");
    act(&mut h, "Write file");
    let saved: Vec<String> = std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.path().display().to_string()).collect();
    assert_eq!(saved.len(), 1, "one file was written: {saved:?}");
    assert_eq!(h.state().state.session_prefs.library.favorite_machines, saved, "the copy is starred");
    let name = "unit-6570-dropped.mch";
    let bytes = mill("DROPPED M").into_bytes();
    h.state_mut().state.add_setup_files(vec![(name.into(), Ok(bytes.clone()))]);
    assert!(h.state().state.session_prefs.library.machine_is_favorite(name), "a file kept for the session is starred");
    h.state_mut().state.session_prefs.library.toggle_machine(name);
    h.state_mut().state.add_setup_files(vec![(name.into(), Ok(bytes))]);
    assert!(!h.state().state.session_prefs.library.machine_is_favorite(name), "the same file again keeps the unstar");
    let _ = std::fs::remove_dir_all(&dir);
}
