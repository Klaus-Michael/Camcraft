//! #5957: the Settings window when something goes wrong. A per-user file
//! that cannot be written is named in the Issues card, Apply and OK keep
//! the window open, and the change stays held for the next try. A theme
//! file that went away while the window was open cannot come back on
//! Cancel: that is named, and every other setting goes back. A theme and
//! colour-vision pair that was valid at open goes back as one, in each
//! order of the picks. Restore page
//! defaults and Cancel in one frame leave the theme as it was. Esc in a
//! field that holds the keys leaves the window open.
//! Gate map: covers ui::state_settings, ui::egui_app::settings_window.
//! Provenance: our own tests over our own window; no vendor material.

use camcraft_app::commands::color_vision_set;
use solidcraft_ui_kit::prefs_window::Button;

use super::snapshot::pick;
use super::*;
use crate::egui_app::issues_card::rows;
use crate::egui_app::theme_files;

/// A shell with both per-user files in `dir` that wears `theme` and
/// `mode`, the window open on the Appearance page.
fn open_wearing(dir: &std::path::Path, theme: &ThemeRef, mode: ColorVision) -> H {
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.state_mut().state.view_store = Some(dir.join(view::FILE_NAME));
    theme_set(&mut h.state_mut().state.session_prefs, theme);
    color_vision_set(&mut h.state_mut().state.session_prefs, mode);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    h.run_steps(4);
    tab(&mut h, Section::Appearance);
    h
}

/// The kit theme `nord` (under Deuteranopia its refusal text is below the
/// floor) and its row label.
fn nord() -> (ThemeRef, String) {
    theme_files::install();
    let name = theme_files::kit_themes().iter().find(|k| k.id == "nord").map(|k| k.name.clone());
    (ThemeRef::Named("nord".into()), name.expect("nord is listed"))
}

/// Cancel after picks, then the theme and colour vision in the state and
/// in the preferences file.
fn cancel_and_read(h: &mut H, dir: &std::path::Path) -> ((ThemeRef, ColorVision), (ThemeRef, ColorVision)) {
    press(h, settings::CANCEL);
    assert!(!window_open(h), "Cancel closes the window");
    let st = &h.state().state;
    assert!(!st.status.contains("no longer passes"), "a pair valid at open is not refused: {}", st.status);
    let stated = prefs::load(&dir.join(prefs::FILE_NAME)).0;
    ((theme_of(&st.session_prefs), color_vision_of(&st.session_prefs)), (stated.theme, stated.color_vision))
}

/// Review of b79dd2acc: the theme went back first, through the pick gate,
/// against the colour vision still picked in the window; `nord` was
/// refused and Dark was saved.
#[test]
fn cancel_puts_back_a_theme_that_the_picked_colour_vision_refuses() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("pair-theme");
    let (nord, label) = nord();
    let mut h = open_wearing(&dir, &nord, ColorVision::Off);
    pick(&mut h, settings::THEME, "Dark");
    pick(&mut h, settings::COLOR_VISION, ColorVision::Deutan.label());
    let st = &h.state().state;
    assert_eq!((theme_of(&st.session_prefs), color_vision_of(&st.session_prefs)), (ThemeRef::Dark, ColorVision::Deutan), "{label}");
    let (now, stated) = cancel_and_read(&mut h, &dir);
    assert_eq!(now, (nord.clone(), ColorVision::Off), "Cancel puts the pair back");
    assert_eq!(stated, (nord, ColorVision::Off), "and the file keeps the pair");
}

/// Review of b79dd2acc: the colour vision went back against the look of
/// the theme still picked in the window (`nord`); Deuteranopia was
/// refused and Off was saved.
#[test]
fn cancel_puts_back_a_colour_vision_that_the_picked_theme_refuses() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("pair-vision");
    let (nord, label) = nord();
    let mut h = open_wearing(&dir, &ThemeRef::Dark, ColorVision::Deutan);
    pick(&mut h, settings::COLOR_VISION, ColorVision::Off.label());
    // The kit themes sit low in the long list: the pointer can miss the
    // row, so it is pressed through AccessKit.
    h.get_by_role_and_label(Role::ComboBox, settings::THEME).click();
    h.run();
    h.get_by_label(&label).click_accesskit();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!((theme_of(&st.session_prefs), color_vision_of(&st.session_prefs)), (nord, ColorVision::Off), "{}", st.status);
    let (now, stated) = cancel_and_read(&mut h, &dir);
    assert_eq!(now, (ThemeRef::Dark, ColorVision::Deutan), "Cancel puts the pair back");
    assert_eq!(stated, (ThemeRef::Dark, ColorVision::Deutan), "and the file keeps the pair");
}

#[test]
fn a_refused_write_is_named_and_keeps_the_window_open() {
    let dir = temp_dir("refused");
    // The view file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut h = shell_harness();
    h.state_mut().state.view_store = Some(blocker.join(view::FILE_NAME));
    h.run();
    settings::open_at(&mut h.state_mut().state, Section::Graphics);
    h.run_steps(4);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    press(&mut h, settings::APPLY);
    assert!(window_open(&h), "a refused Apply keeps the window open");
    let said = h.state().state.status.clone();
    let reason = h.state().state.issues_view.reasons.get("Settings write").unwrap_or_default().to_owned();
    assert!(said.contains("settings not kept") && said.contains("see Issues") && !said.contains("view file"), "the word only: {said}");
    assert!(reason.contains("view file"), "the reason is a row of the card: {reason}");
    assert_ne!(said, "settings applied");
    press(&mut h, settings::OK);
    assert!(window_open(&h), "a refused OK keeps the window open");
    assert!(!window_button(&h, settings::APPLY).accesskit_node().is_disabled(), "the change is still to apply");
    assert_eq!(h.state().state.line_width, LineWidth::Heavy, "the choice stays shown");
    // A folder that can be written takes the held change on the next OK.
    h.state_mut().state.view_store = Some(dir.join(view::FILE_NAME));
    press(&mut h, settings::OK);
    assert!(!window_open(&h), "OK closes once the file is written");
    assert_eq!(view::load(&dir.join(view::FILE_NAME)).0.line_width, LineWidth::Heavy, "kept on the next OK");
}

#[test]
fn a_theme_file_that_went_away_is_named_and_the_rest_goes_back() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("theme-gone");
    let file = dir.join("mine.json");
    std::fs::write(&file, r#"{"format":"camcraft-theme/1","descriptor":{"name":"Mine"},"base":"dark"}"#)
        .expect("write the theme file");
    let mine = ThemeRef::File(file.to_string_lossy().into_owned());
    let mut h = shell_harness();
    theme_set(&mut h.state_mut().state.session_prefs, &mine);
    h.run_steps(2);
    settings::open_at(&mut h.state_mut().state, Section::Appearance);
    h.run_steps(4);
    h.get_by_role_and_label(Role::ComboBox, settings::THEME).click();
    h.run();
    h.get_by_label("Light").click();
    h.run_steps(3);
    tab(&mut h, Section::Graphics);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    std::fs::remove_file(&file).expect("the theme file goes away");
    press(&mut h, settings::CANCEL);
    assert!(!window_open(&h), "the window still closes");
    let st = &h.state().state;
    assert_eq!(st.line_width, LineWidth::Normal, "the rest goes back");
    assert_eq!(theme_of(&st.session_prefs), ThemeRef::Named("light".into()), "the theme in force stays");
    assert!(st.status.contains("without the colour theme"), "named: {}", st.status);
}

#[test]
fn restore_page_defaults_then_cancel_in_one_frame_keeps_the_theme() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let light = ThemeRef::Named("light".into());
    let mut h = shell_harness();
    theme_set(&mut h.state_mut().state.session_prefs, &light);
    h.run_steps(2);
    settings::open_at(&mut h.state_mut().state, Section::Appearance);
    h.run_steps(4);
    let st = &mut h.state_mut().state;
    settings::press(st, Button::Defaults).expect("Restore page defaults");
    assert_eq!(theme_of(&st.session_prefs), ThemeRef::Dark, "the default theme is set at once, not queued");
    assert!(st.pending.is_empty(), "nothing waits for a later frame");
    settings::press(st, Button::Cancel).expect("Cancel");
    h.run_steps(3);
    assert_eq!(theme_of(&h.state().state.session_prefs), light, "Cancel in the same frame puts the theme back");
}

#[test]
fn cancel_keeps_a_change_made_outside_the_window() {
    let dir = temp_dir("outside");
    let mut h = open_on(&dir, Section::Graphics);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    // The window is not modal: the zoom keys still work while it is open.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Plus);
    h.run_steps(3);
    assert_eq!(h.state().state.ui_scale, view::UiScale::P125, "Ctrl+Plus works with the window open");
    // #7558: a wheel setting changed outside the window also stays.
    h.state_mut().state.wheel.zoom_reverse = true;
    h.run_steps(2);
    press(&mut h, settings::CANCEL);
    let st = &h.state().state;
    assert_eq!(st.line_width, LineWidth::Normal, "the window's change goes back");
    assert_eq!(st.ui_scale, view::UiScale::P125, "the change from outside stays");
    assert!(st.wheel.zoom_reverse, "the wheel change from outside stays");
    assert_eq!(view::load(&dir.join(view::FILE_NAME)).0.ui_scale, view::UiScale::P125, "and is kept");
}

#[test]
fn cancel_after_a_partly_failed_apply_puts_the_cadmpeg_path_back_in_the_file() {
    let dir = temp_dir("partly");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let program = dir.join("cadmpeg-stand-in");
    std::fs::write(&program, b"#!/bin/sh\n").expect("write the stand-in program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make it runnable");
    }
    let program = program.to_string_lossy().into_owned();
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.state_mut().state.view_store = Some(blocker.join(view::FILE_NAME));
    h.run();
    settings::open_at(&mut h.state_mut().state, Section::Tools);
    h.run_steps(4);
    super::snapshot::enter_cadmpeg(&mut h, &program);
    assert_eq!(h.state().state.cadmpeg_path().as_deref(), Some(program.as_str()), "{}", h.state().state.status);
    tab(&mut h, Section::Graphics);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    press(&mut h, settings::APPLY);
    assert!(window_open(&h), "the view file is refused");
    let file = dir.join(prefs::FILE_NAME);
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "the path was written first");
    press(&mut h, settings::CANCEL);
    assert_eq!(prefs::load(&file).0.cadmpeg_path, None, "Cancel puts the file's path back");
    assert_eq!(h.state().state.cadmpeg_path(), None);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn escape_in_the_cadmpeg_field_leaves_the_window_open() {
    let dir = temp_dir("esc-field");
    let mut h = open_on(&dir, Section::Tools);
    h.get_by_role_and_label(Role::TextInput, "cadmpeg program").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "cadmpeg program").type_text("/x");
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(window_open(&h), "Esc leaves the field, not the window");
    assert!(h.state().state.settings.filter.is_empty(), "the typing went to the field, not the search");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!window_open(&h), "the next Esc is Cancel");
}

/// Third review: a cadmpeg path another writer put in the file while the
/// window was open is not this window's to take back on Cancel.
#[test]
fn cancel_leaves_a_cadmpeg_path_written_from_outside() {
    let dir = temp_dir("outside-path");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Tools);
    let (mut stated, _) = prefs::load(&file);
    stated.cadmpeg_path = Some("/written/by/another/writer".into());
    prefs::save(&file, &stated).expect("an outside write");
    h.run_steps(2);
    press(&mut h, settings::CANCEL);
    assert!(!window_open(&h), "Cancel closes the window");
    assert_eq!(
        prefs::load(&file).0.cadmpeg_path.as_deref(),
        Some("/written/by/another/writer"),
        "Cancel of an unchanged window leaves the outside write"
    );
}

/// #6303: a held preferences write that fails at Apply stands as one
/// failed row in the Issues card, until a write lands.
#[test]
fn a_refused_held_preferences_write_is_a_row_until_the_write_lands() {
    let dir = temp_dir("held-prefs-row");
    // The preferences file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(blocker.join(prefs::FILE_NAME));
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    h.run_steps(4);
    tab(&mut h, Section::Appearance);
    pick(&mut h, settings::THEME, "Light");
    press(&mut h, settings::APPLY);
    assert!(window_open(&h), "a refused Apply keeps the window open");
    let said = h.state().state.status.clone();
    let reason = h.state().state.issues_view.reasons.get("Settings write").unwrap_or_default().to_owned();
    assert!(said.contains("settings not kept") && said.contains("see Issues") && !said.contains("preferences file"), "the word only: {said}");
    assert!(reason.contains("preferences file"), "the reason is a row of the card: {reason}");
    let row = rows::collect(&h.state().state)
        .into_iter()
        .find(|r| r.fix == rows::Fix::OpenSettings)
        .expect("the refused write is a row of the card");
    assert_eq!(row.level, rows::Level::Failed);
    assert!(row.cause.starts_with("Preferences not saved:"), "{}", row.cause);
    // A folder that can be written takes the held write on the next OK.
    h.state_mut().state.prefs_store = Some(dir.join(prefs::FILE_NAME));
    press(&mut h, settings::OK);
    assert!(!window_open(&h), "OK closes once the file is written");
    let rows_after = rows::collect(&h.state().state);
    assert!(rows_after.iter().all(|r| r.fix != rows::Fix::OpenSettings), "the row goes with the landed write");
    assert_eq!(prefs::load(&dir.join(prefs::FILE_NAME)).0.theme, ThemeRef::Named("light".into()), "the held pick lands");
}
