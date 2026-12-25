//! #1876: the "cadmpeg program" row in Settings > Tools and import. A path
//! that the converter can start is kept in `prefs.json` at once; a relative
//! path and a path that is no program are refused by name and change
//! nothing; an empty field clears the path (PATH is searched again).
//! Provenance: our own tests over our own window; no vendor material.

use egui::{Event, Key, Modifiers};

use super::*;

const ROW: &str = "cadmpeg program";

/// Select the field's text, type `text` and press Enter.
fn enter(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::TextInput, ROW).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    if text.is_empty() {
        h.input_mut().events.push(Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    } else {
        h.get_by_role_and_label(Role::TextInput, ROW).type_text(text);
    }
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn the_cadmpeg_path_row_keeps_refuses_and_clears() {
    let dir = temp_dir("cadmpeg-row");
    let file = dir.join(prefs::FILE_NAME);
    let program = dir.join("cadmpeg-test-program");
    std::fs::write(&program, b"#!/bin/sh\n").expect("write the stand-in program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make it runnable");
    }
    let program = program.to_string_lossy().into_owned();
    let mut h = open_on(&dir, Section::Tools);
    let dirty = h.state().state.history.is_dirty();

    enter(&mut h, &program);
    assert_eq!(prefs::load(&file).0.cadmpeg_path, None, "held until Apply");
    super::apply(&mut h);
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "kept on Apply: {}", h.state().state.status);

    enter(&mut h, "bin/cadmpeg");
    let said = h.state().state.status.clone();
    assert!(said.contains("must be absolute"), "{said}");
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "a refusal keeps the path");

    let gone = dir.join("no-such-program").to_string_lossy().into_owned();
    enter(&mut h, &gone);
    let said = h.state().state.status.clone();
    assert!(said.contains("no-such-program") && said.contains("not a program file"), "{said}");
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "a refusal keeps the path");

    enter(&mut h, "");
    super::apply(&mut h);
    assert_eq!(prefs::load(&file).0.cadmpeg_path, None, "an empty field clears the path: {}", h.state().state.status);
    assert_eq!(h.state().state.history.is_dirty(), dirty, "a setting is not an unsaved change");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

/// A stand-in program file in `dir` that the row accepts.
fn stand_in(dir: &std::path::Path) -> String {
    let program = dir.join("cadmpeg-stand-in");
    std::fs::write(&program, b"#!/bin/sh\n").expect("write the stand-in program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make it runnable");
    }
    program.to_string_lossy().into_owned()
}

/// Click the field and type `text`, without leaving it.
fn type_in(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::TextInput, ROW).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, ROW).type_text(text);
    h.run_steps(2);
}

/// #5957 review: a page change while the field has the keys keeps the
/// typed path, and the keys go back to the window.
#[test]
fn a_page_change_keeps_the_typed_path_and_lets_the_keys_go() {
    let dir = temp_dir("cadmpeg-tab");
    let program = stand_in(&dir);
    let mut h = open_on(&dir, Section::Tools);
    type_in(&mut h, &program);
    assert!(h.state().state.prefs_hold.keys, "the field holds the keys");
    super::tab(&mut h, Section::Graphics);
    h.run_steps(2);
    assert!(!h.state().state.prefs_hold.keys, "the field is gone: the keys go back to the window");
    assert_eq!(h.state().state.cadmpeg_path().as_deref(), Some(program.as_str()), "the typed path is kept");
    h.event(egui::Event::Text("anti".into()));
    h.run_steps(3);
    assert_eq!(h.state().state.settings.filter, "anti", "typing reaches the search again");
    super::press(&mut h, settings::OK);
    assert_eq!(prefs::load(&dir.join(prefs::FILE_NAME)).0.cadmpeg_path.as_deref(), Some(program.as_str()), "kept on OK");
}

/// #8224: Escape in the field drops the typed text: the kept path stays,
/// nothing is refused or held, and the window stays open (the field had
/// the keys, so Escape was not the window's Cancel).
#[test]
fn escape_drops_the_typed_path() {
    let dir = temp_dir("cadmpeg-escape");
    let program = stand_in(&dir);
    let mut h = open_on(&dir, Section::Tools);
    enter(&mut h, &program);
    let said = h.state().state.status.clone();
    // A path the row would accept, so a commit on Escape would show.
    let other = stand_in(&temp_dir("cadmpeg-escape-other"));
    // Select the kept path and type over it, without leaving the field.
    h.get_by_role_and_label(Role::TextInput, ROW).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    h.get_by_role_and_label(Role::TextInput, ROW).type_text(&other);
    h.run_steps(2);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, ROW).accesskit_node().value().as_deref(), Some(other.as_str()), "typed over");
    h.input_mut().events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    assert!(super::window_open(&h), "the window stays open");
    assert_eq!(h.state().state.cadmpeg_path().as_deref(), Some(program.as_str()), "the kept path stays: {}", h.state().state.status);
    assert_eq!(h.state().state.status, said, "nothing is refused or held");
    let shown = h.get_by_role_and_label(Role::TextInput, ROW).accesskit_node().value();
    assert_eq!(shown.as_deref().unwrap_or_default(), program, "the field shows the kept path again");
}

/// #5957 review: a held path is not in the file, which an import reads,
/// until Apply; the status says so.
#[test]
fn a_held_path_says_an_import_uses_it_after_apply() {
    let dir = temp_dir("cadmpeg-held");
    let program = stand_in(&dir);
    let mut h = open_on(&dir, Section::Tools);
    enter(&mut h, &program);
    let said = h.state().state.status.clone();
    assert!(said.contains("kept on Apply") && said.contains("an import uses it from then on"), "{said}");
    assert_eq!(prefs::load(&dir.join(prefs::FILE_NAME)).0.cadmpeg_path, None, "the file an import reads is unchanged");
}

/// #5957 review: a typed path goes with the window when it closes.
#[test]
fn a_typed_path_goes_with_the_window() {
    let dir = temp_dir("cadmpeg-close");
    let mut h = open_on(&dir, Section::Tools);
    type_in(&mut h, "/typed/but/not/kept");
    // Closed while the field still has the keys (a close from a command).
    settings::cancel(&mut h.state_mut().state);
    h.run_steps(4);
    assert!(!super::window_open(&h), "the window is closed");
    settings::open_at(&mut h.state_mut().state, Section::Tools);
    h.run_steps(4);
    let shown = h.get_by_role_and_label(Role::TextInput, ROW).accesskit_node().value();
    assert_eq!(shown.as_deref().unwrap_or_default(), "", "the field shows the kept path, not the old draft");
    assert_eq!(h.state().state.cadmpeg_path(), None);
}
