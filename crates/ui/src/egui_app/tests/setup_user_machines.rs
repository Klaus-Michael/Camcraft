//! #2358: the setup's Machine page lists the user's own machines - the
//! `.mch` files in the user machines folder - first in its "Library"
//! list, above the shipped ones. Picking one mounts it through the
//! undoable catalogue command, a refused file is listed with its reason
//! and cannot be picked, and "Load other" opens in the user folder.
//! Structural: labels, order, enabled state and commands, no pixels.
//!
//! Provenance: our own tests, specced from issue #2358; no vendor
//! material.
//!
//! Gate map (M4.4): covers ui::egui_app::machine_page, ui::egui_app::machines_pane, ui::state, app::machine::library.

use std::path::{Path, PathBuf};

use super::machines_pane::harness_with_user_dir;
use super::*;
use crate::state::SetupPage;
use camcraft_app::machine::library::MachineEntry;

type H = Harness<'static, ShellUi>;

/// A valid three-axis mill named `model`.
fn mill(model: &str) -> String {
    format!(
        r#"{{
      "general": {{ "model": "{model}", "kind": "mill" }},
      "kinematics": {{ "default": {{ "units": {{ "length": "mm" }}, "parts": [
        {{ "name": "X", "type": "linear", "travel": {{ "min": 0.0, "max": 300.0 }} }},
        {{ "name": "Y", "type": "linear", "travel": {{ "min": 0.0, "max": 200.0 }} }},
        {{ "name": "Z", "type": "linear", "travel": {{ "min": -100.0, "max": 0.0 }} }}
      ] }} }}
    }}"#
    )
}

/// A fresh user machines folder holding `files` (name, text).
fn user_dir(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft_ui_setup_user_machines_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    for (name, text) in files {
        std::fs::write(d.join(name), text).expect("write a machine file");
    }
    d
}

/// A tall shell on `dir`, with Setup1 on the Tormach 770MX and its
/// Machine page open.
fn machine_page_on(dir: &Path) -> H {
    let mut h = harness_with_user_dir(Some(dir.to_path_buf()));
    h.set_size(Vec2::new(1280.0, 800.0));
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.run_steps(3);
    h
}

fn entry(dir: &Path, file: &str) -> MachineEntry {
    MachineEntry::from_file(&dir.join(file))
}

/// #6570: the page's "Change..." brings the Library page to the front; a
/// user machine mounted there is named on the summary line, and undo restores
/// the last machine.
#[test]
fn change_opens_the_library_and_a_user_machine_mounts_and_undoes() {
    let dir = user_dir("pick", &[("my-mill.mch", &mill("MY MILL"))]);
    let mut h = machine_page_on(&dir);
    let before = camcraft_app::machine::of(&h.state().state.world);
    h.get_by_label("Change...").click();
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.page, crate::egui_app::machines_window::Page::Library);
    assert!(h.state().state.pending.is_empty(), "Change... queues no command");
    let mine = entry(&dir, "my-mill.mch");
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(mine.source.clone()));
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(camcraft_app::machine::of(&st.world).0, mine.source.mount_path(), "status: {}", st.status);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before, "undo restores the machine");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_other_starts_in_the_user_machines_folder_when_it_exists() {
    use crate::egui_app::machines_pane::dialog_start;
    let dir = user_dir("dialog", &[]);
    assert_eq!(dialog_start(Some(&dir)), Some(dir.as_path()), "an existing folder");
    let gone = dir.join("not-there");
    assert_eq!(dialog_start(Some(&gone)), None, "a missing folder: the dialog's own default");
    assert_eq!(dialog_start(None), None, "no user folder");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6570: the room of the setup's machine page - the Machines window's left
/// column (the page left Properties).
fn properties_pane(h: &H) -> egui::Rect {
    super::machines_window::left_column_room(h)
}

/// #5000: the Library row and each overview row under it start and end
/// inside the page's column. The labels are the page's own words that
/// no other pane draws ("Machine" is also a tree node).
fn assert_rows_in_pane(h: &H, why: &str) {
    let pane = properties_pane(h);
    for label in ["Library", "Change...", "Kind", "Spindle", "Axes", "Coolant", "Source"] {
        let all: Vec<egui::Rect> = h
            .query_all_by_label(label)
            .map(|n| n.rect())
            .filter(|r| super::machines_window::in_left_column(h, *r) && r.center().y <= pane.bottom())
            .collect();
        assert_eq!(all.len(), 1, "{why}: {label:?} drawn once: {all:?}");
        let r = all[0];
        assert!(r.left() >= pane.left() - 0.5, "{why}: {label:?} starts left of the pane: {r:?} vs {pane:?}");
        assert!(r.right() <= pane.right() + 0.5, "{why}: {label:?} ends right of the pane: {r:?} vs {pane:?}");
    }
}

#[test]
fn a_long_library_label_keeps_the_machine_page_rows_inside_the_pane() {
    let file = "a-user-machine-with-a-very-long-file-name-for-the-library-row.mch";
    let dir = user_dir("long_label", &[(file, &mill("LONG NAME MILL"))]);
    let mut h = machine_page_on(&dir);
    assert_rows_in_pane(&h, "built-in machine");
    let long = entry(&dir, file);
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(long.source.clone()));
    h.run_steps(4);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world).0, long.source.mount_path(), "the long machine is mounted");
    assert_rows_in_pane(&h, "long library label");
    let _ = std::fs::remove_dir_all(&dir);
}
