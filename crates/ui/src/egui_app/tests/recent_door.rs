//! #662: recent projects and models in the File menu (flow slice 21; before
//! on the ribbon's Open and Model buttons). A save / open / import fills the
//! lists; "Open recent" and "Import recent" list the files by name, then
//! "Clear recent" (AccessKit-labelled rows); a click on an entry opens it
//! through Open's own path (a dirty current document is parked); a missing
//! file says "(missing)" and is refused by name; Clear recent empties the list;
//! with no entries the row is greyed and says why. The lists
//! survive a restart through the per-user file.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::egui_app::recent_drop, ui::state (state_recent), ui::unsaved.

use std::path::PathBuf;

use camcraft_app::recent::{RecentFiles, RecentKind};

use super::super::recent_drop::{CLEAR, IMPORT_RECENT, NO_RECENT, OPEN_RECENT};
use super::*;

/// The rows of the open list, top to bottom (#5959): the kit's popup rows
/// all have the width and the left edge of its Clear recent row.
fn list_labels(h: &Harness<'static, ShellUi>) -> Vec<String> {
    use egui_kittest::kittest::NodeT;
    let clear = h.get_by_role_and_label(egui::accesskit::Role::Button, CLEAR).rect();
    let mut rows: Vec<(f32, String)> = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .filter(|n| (n.rect().left() - clear.left()).abs() < 0.5 && (n.rect().width() - clear.width()).abs() < 0.5)
        .filter_map(|n| n.accesskit_node().label().map(|l| (n.rect().top(), l)))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, l)| l).collect()
}

/// Open the File menu's submenu of the recent projects or models.
fn open_list(h: &mut Harness<'static, ShellUi>, kind: RecentKind) {
    let via = if kind == RecentKind::Project { OPEN_RECENT } else { IMPORT_RECENT };
    super::menu_acts::open_flyout(h, "File", via, (egui::accesskit::Role::Button, CLEAR));
}

/// A fresh folder for one test, canonical (macOS temp is a symlink).
fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-recent-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical folder")
}

fn cube_path() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl")
}

/// A saved copy of the seeded document at `path`, written by another
/// State so the harness's own document stays as it is.
fn saved_project(path: &std::path::Path) {
    let mut other = State::new();
    world::seed(&mut other);
    other.save_project_path(path.to_path_buf());
    assert!(path.is_file(), "fixture project saved: {}", other.status);
}

#[test]
fn the_list_has_the_entries_then_clear_with_accesskit_labels() {
    let d = temp_dir("structural");
    let (a, b) = (d.join("a.camproj"), d.join("b.camproj"));
    saved_project(&a);
    saved_project(&b);
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        st.recent.add(RecentKind::Project, &a);
        st.recent.add(RecentKind::Project, &b);
        st.recent.add(RecentKind::Project, &d.join("gone.camproj"));
    }
    h.run();
    assert!(h.query_by_label(CLEAR).is_none(), "the list is closed until pressed");
    open_list(&mut h, RecentKind::Project);
    let labels: Vec<String> = list_labels(&h);
    assert_eq!(labels, ["gone.camproj (missing)", "b.camproj", "a.camproj", CLEAR], "newest first");
    for label in &labels {
        h.get_by_role_and_label(egui::accesskit::Role::Button, label);
    }
    // The Model list is its own, and empty.
    assert!(h.state().state.recent.list(RecentKind::Model).is_empty());
}

#[test]
fn a_click_on_an_entry_opens_it_through_open() {
    let d = temp_dir("open");
    let path = d.join("job.camproj");
    let mut h = shell_harness();
    // Saving fills the list (Save / Save As are noted) and leaves the
    // document clean, so the open needs no prompt.
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    h.run_steps(2);
    assert_eq!(h.state().state.recent.list(RecentKind::Project), std::slice::from_ref(&path));
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    assert_eq!(h.state().state.project_path, None);
    open_list(&mut h, RecentKind::Project);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "job.camproj").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert_eq!(st.project_path.as_deref(), Some(path.as_path()), "status: {}", st.status);
    assert!(st.status.starts_with("project is already open"), "{}", st.status);
    assert!(model::find_by_name(&st.world, "Block").is_some(), "the saved document came back");
}

#[test]
fn a_recent_project_over_unsaved_changes_opens_in_another_tab() {
    let d = temp_dir("unsaved");
    let path = d.join("other.camproj");
    saved_project(&path);
    let mut h = shell_harness();
    assert!(h.state().state.history.is_dirty(), "the seed is unsaved work");
    h.state_mut().state.recent.add(RecentKind::Project, &path);
    h.run();
    open_list(&mut h, RecentKind::Project);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "other.camproj").click();
    h.run_steps(3);
    assert!(h.state().state.unsaved_prompt.is_none(), "Open keeps the dirty tab");
    assert_eq!(h.state().state.project_path.as_deref(), Some(path.as_path()));
    assert_eq!(h.state().state.document_count(), 2);
}

#[test]
fn a_missing_entry_is_refused_by_name() {
    let d = temp_dir("missing");
    let gone = d.join("gone.camproj");
    let mut h = shell_harness();
    h.state_mut().state.recent.add(RecentKind::Project, &gone);
    let dirty = h.state().state.history.is_dirty();
    h.run();
    open_list(&mut h, RecentKind::Project);
    // #5959: the kit row of a gone file stays pickable; the pick refuses
    // it by name.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "gone.camproj (missing)").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.reason_only_in_card("gone.camproj is missing"), "refused by name: {}", st.issues_view.reasons.text());
    assert!(st.unsaved_prompt.is_none(), "a missing file asks nothing");
    assert_eq!(st.project_path, None, "nothing opened");
    assert_eq!(st.history.is_dirty(), dirty, "the document is untouched");
    assert!(model::find_by_name(&st.world, "Block").is_some());
    // The same refusal holds for a queued command (the file went
    // between the frame that drew it and the click).
    h.state_mut().state.pending.push_back(CommandKind::OpenRecent(RecentKind::Model, d.join("gone.stl")));
    h.run_steps(2);
    assert!(h.state().state.reason_only_in_card("gone.stl is missing"), "{}", h.state().state.issues_view.reasons.text());
}

#[test]
fn clear_recent_empties_the_list() {
    let mut h = shell_harness();
    h.state_mut().state.recent.add(RecentKind::Model, &cube_path());
    h.run();
    open_list(&mut h, RecentKind::Model);
    h.get_by_role_and_label(egui::accesskit::Role::Button, CLEAR).click();
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.recent.list(RecentKind::Model).is_empty(), "Clear recent empties it");
    assert!(h.query_by_label(CLEAR).is_none(), "the list is gone");
}

#[test]
fn a_recent_model_imports_through_the_worker_and_is_noted() {
    let d = temp_dir("model");
    let copy = d.join("bracket.stl");
    std::fs::copy(cube_path(), &copy).expect("copy the cube fixture");
    let mut h = shell_harness();
    h.state_mut().state.recent.add(RecentKind::Model, &copy);
    h.state_mut().state.recent.add(RecentKind::Model, &cube_path());
    h.run();
    open_list(&mut h, RecentKind::Model);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "bracket.stl").click();
    h.run_steps(2);
    h.state_mut().state.settle();
    h.run_steps(2);
    let st = &h.state().state;
    assert!(model::find_by_name(&st.world, "bracket").is_some(), "status: {}", st.status);
    assert_eq!(st.recent.list(RecentKind::Model).first(), Some(&copy), "the import moved it to the top");
}

/// With no recent files the submenus are greyed and say why; Open… and
/// Import model… stand above them and open the dialogs.
#[test]
fn an_empty_list_is_greyed_and_the_dialog_rows_stand_above_it() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    // Undrained: the queued dialog commands are read, never run.
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame_undrained, ShellUi::seeded());
    h.run();
    for (row, list, model) in [("Open\u{2026}", OPEN_RECENT, false), ("Import model\u{2026}", IMPORT_RECENT, true)] {
        h.get_by_role_and_label(Role::Button, panes::FILE_MENU).click();
        assert!(super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::Button, list).is_some()), "the File menu has {list}");
        assert!(h.get_by_role_and_label(Role::Button, list).accesskit_node().is_disabled(), "{list} is greyed: {NO_RECENT}");
        let (above, below) = (h.get_by_role_and_label(Role::Button, row).rect(), h.get_by_role_and_label(Role::Button, list).rect());
        assert!(above.bottom() <= below.top() + 0.5, "{list} stands under {row}");
        h.get_by_role_and_label(Role::Button, row).click();
        h.run_steps(2);
        let queued = h.state().state.pending.iter().any(|c| {
            if model { matches!(c, CommandKind::OpenModelDialog) } else { matches!(c, CommandKind::OpenProjectDialog) }
        });
        assert!(queued, "{row} opens the dialog");
        h.state_mut().state.pending.clear();
        h.run_steps(2);
    }
}

#[test]
fn the_lists_survive_a_restart_and_a_corrupt_file_starts_empty() {
    let d = temp_dir("restart");
    let file = d.join("recent.json");
    let project = d.join("kept.camproj");
    let mut first = State::new();
    world::seed(&mut first);
    first.load_recent_from(file.clone());
    first.save_project_path(project.clone());
    // A "restart": a new State reading the same file.
    let mut second = State::new();
    second.load_recent_from(file.clone());
    assert_eq!(second.recent.list(RecentKind::Project), &[project]);
    std::fs::write(&file, "{ not json").expect("corrupt the file");
    let mut third = State::new();
    third.load_recent_from(file);
    assert_eq!(third.recent, RecentFiles::default(), "a corrupt file starts empty");
    assert!(third.status.contains("starting empty"), "and says so: {}", third.status);
}
