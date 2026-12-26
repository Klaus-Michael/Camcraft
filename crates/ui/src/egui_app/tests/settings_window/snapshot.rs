//! #5957: the Settings window works on a snapshot, as the kit's
//! Preferences window does. A choice shows at once and the per-user files
//! wait; Apply writes them and keeps the window open, OK writes them and
//! closes it, and Cancel, Esc and the app bar's gear put every setting of
//! every page back and write nothing that the window changed.
//! Gate map: covers ui::state_settings, ui::egui_app::settings_window.
//! Provenance: our own tests over our own window; no vendor material.

use super::*;
use crate::egui_app::nav_presets;
use crate::egui_app::settings_navigation::MOUSE_MAPPING;
#[cfg(target_os = "windows")]
use crate::egui_app::settings_navigation::{
    SPACE_MOUSE, SPACE_MOUSE_INVERT, SPACE_MOUSE_ROLL, SPACE_MOUSE_SPEED,
};

/// Every setting of every page, as the state holds it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Values {
    theme: ThemeRef,
    vision: ColorVision,
    ui_scale: view::UiScale,
    line_width: LineWidth,
    antialias: Antialias,
    shadow: bool,
    occlusion: bool,
    names: bool,
    holders: bool,
    offline: bool,
    updates: bool,
    toolbar: Option<Vec<String>>,
    mapping: Option<String>,
    /// #7558: the four wheel settings.
    wheel: camcraft_app::prefs::WheelPrefs,
    /// #6717: the 3D mouse settings.
    space_mouse_enabled: bool,
    space_mouse_roll: bool,
    space_mouse_speed: f32,
    space_mouse_invert: [bool; 6],
    cadmpeg: Option<String>,
    notice: Option<String>,
}

pub(super) fn values(h: &H) -> Values {
    let st = &h.state().state;
    Values {
        theme: theme_of(&st.session_prefs),
        vision: color_vision_of(&st.session_prefs),
        ui_scale: st.ui_scale,
        line_width: st.line_width,
        antialias: st.antialias,
        shadow: st.ground_shadow,
        occlusion: st.ambient_occlusion,
        names: st.show_gizmo_names,
        holders: st.import_tool_holders,
        offline: st.ai_chat.offline_only,
        updates: st.check_for_updates,
        toolbar: st.viewport_toolbar.clone(),
        mapping: st.mouse_mapping.clone(),
        wheel: st.wheel.clone(),
        space_mouse_enabled: st.space_mouse_enabled,
        space_mouse_roll: st.space_mouse_roll,
        space_mouse_speed: st.space_mouse_speed,
        space_mouse_invert: st.space_mouse_invert,
        cadmpeg: st.cadmpeg_path(),
        notice: st.update_available.as_ref().map(|r| r.version.clone()),
    }
}

/// The two per-user files as they read now.
fn files(dir: &std::path::Path) -> (prefs::ViewPrefs, view::ViewPrefs) {
    (prefs::load(&dir.join(prefs::FILE_NAME)).0, view::load(&dir.join(view::FILE_NAME)).0)
}

/// A program file that the cadmpeg row accepts.
fn program(dir: &std::path::Path) -> String {
    let program = dir.join("cadmpeg-stand-in");
    std::fs::write(&program, b"#!/bin/sh\n").expect("write the stand-in program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make it runnable");
    }
    program.to_string_lossy().into_owned()
}

/// Type `text` into the cadmpeg field (on the Tools page) and press Enter:
/// a change the window makes (one set from outside it, Cancel keeps).
pub(super) fn enter_cadmpeg(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::TextInput, "cadmpeg program").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "cadmpeg program").type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// Pick `entry` in the combo box `combo`.
pub(super) fn pick(h: &mut H, combo: &str, entry: &str) {
    h.get_by_role_and_label(Role::ComboBox, combo).click();
    h.run();
    h.get_by_label(entry).click();
    h.run_steps(3);
}

/// Change every setting on every page, with an update notice up first.
fn change_every_page(h: &mut H, dir: &std::path::Path) {
    tab(h, Section::Appearance);
    pick(h, settings::COLOR_VISION, ColorVision::Deutan.label());
    pick(h, settings::THEME, "Light");
    tab(h, Section::Graphics);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    h.get_by_label("Off").click();
    h.run_steps(2);
    h.get_by_label("Quality").click();
    h.run_steps(2);
    h.get_by_label(moved::SHOW_ORIGIN_NAMES).click();
    h.run_steps(2);
    tab(h, Section::Tools);
    h.get_by_label(moved::IMPORT_HOLDERS).click();
    h.run_steps(2);
    let program = program(dir);
    enter_cadmpeg(h, &program);
    assert_eq!(h.state().state.cadmpeg_path().as_deref(), Some(program.as_str()), "{}", h.state().state.status);
    tab(h, Section::Ai);
    h.get_by_label(moved::OFFLINE_ONLY).click();
    h.run_steps(2);
    tab(h, Section::Toolbar);
    h.query_all_by_role_and_label(Role::Button, "Remove").next().expect("a Remove row").click();
    h.run_steps(3);
    tab(h, Section::Navigation);
    pick(h, MOUSE_MAPPING, nav_presets::preset(Some("fusion")).label);
    // #7558: the three wheel checkboxes and the speed slider.
    super::navigation_page::wheel_edits(h);
    // #6717: the 3D mouse switch, the roll switch and one invert row.
    // Windows only: the rows are drawn there, the only platform with a reader.
    #[cfg(target_os = "windows")]
    space_mouse_edits(h);
    tab(h, Section::Updates);
    h.get_by_label(settings::CHECK_FOR_UPDATES).click();
    h.run_steps(2);
    // Last: the harness's pointer misses under a UI zoom.
    tab(h, Section::Appearance);
    pick(h, settings::UI_SCALE, "125 %");
}

/// The numeric field drawn on the 3D mouse speed row. Windows only,
/// with the rows.
#[cfg(target_os = "windows")]
fn speed_field<'a>(h: &'a H) -> egui_kittest::Node<'a> {
    let bounds = h.get_by_role_and_label(Role::Label, SPACE_MOUSE_SPEED).rect();
    h.query_all_by_role(Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("the 3D mouse speed field on its row")
}

/// #6717: the 3D mouse edits through the page: the switch, the roll
/// switch, one invert row and the speed field, each showing at once.
/// The speed goes through the numeric field like a person types it: a
/// direct state write would read as an outside change and Cancel would
/// (correctly) keep it. Windows only, with the rows.
#[cfg(target_os = "windows")]
fn space_mouse_edits(h: &mut H) {
    h.get_by_label(SPACE_MOUSE).click();
    h.run_steps(2);
    h.get_by_label(SPACE_MOUSE_ROLL).click();
    h.run_steps(2);
    h.get_by_label(SPACE_MOUSE_INVERT[0]).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Label, SPACE_MOUSE_SPEED).scroll_to_me();
    h.run();
    speed_field(h).click();
    h.run();
    speed_field(h).type_text("2.5");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().state.space_mouse_speed, 2.5, "the typed speed shows at once");
}

/// A shell on `dir` with an update notice up, the window open.
fn open_with_notice(dir: &std::path::Path) -> H {
    let mut h = open_on(dir, Section::Appearance);
    press(&mut h, settings::CANCEL);
    h.state_mut().state.update_available = Some(camcraft_app::update_check::ReleaseInfo {
        version: "99.0.0".into(),
        release_notes_url: "https://github.com/NeoTech/Camcraft/releases".into(),
    });
    settings::open_at(&mut h.state_mut().state, Section::Appearance);
    h.run_steps(4);
    h
}

#[test]
fn cancel_puts_every_setting_back_and_writes_nothing() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("cancel");
    let mut h = open_with_notice(&dir);
    let before = values(&h);
    change_every_page(&mut h, &dir);
    let changed = values(&h);
    // Every field moved, so a restore line that is left out goes red.
    let mut moved: Vec<(&str, bool)> = vec![
        ("theme", changed.theme == before.theme),
        ("vision", changed.vision == before.vision),
        ("ui scale", changed.ui_scale == before.ui_scale),
        ("line width", changed.line_width == before.line_width),
        ("antialias", changed.antialias == before.antialias),
        ("shadow", changed.shadow == before.shadow),
        ("occlusion", changed.occlusion == before.occlusion),
        ("names", changed.names == before.names),
        ("holders", changed.holders == before.holders),
        ("offline", changed.offline == before.offline),
        ("updates", changed.updates == before.updates),
        ("toolbar", changed.toolbar == before.toolbar),
        ("mapping", changed.mapping == before.mapping),
        ("wheel", changed.wheel == before.wheel),
        ("cadmpeg", changed.cadmpeg == before.cadmpeg),
        ("notice", changed.notice == before.notice),
    ];
    // Windows only: the 3D mouse rows are drawn there, the only
    // platform with a reader; off Windows they never move. A runtime
    // cfg! (not a cfg attribute) keeps `mut` used in every build.
    if cfg!(target_os = "windows") {
        moved.extend([
            ("3D mouse", changed.space_mouse_enabled == before.space_mouse_enabled),
            ("3D mouse roll", changed.space_mouse_roll == before.space_mouse_roll),
            ("3D mouse speed", changed.space_mouse_speed == before.space_mouse_speed),
            ("3D mouse invert", changed.space_mouse_invert == before.space_mouse_invert),
        ]);
    }
    for (what, same) in moved {
        assert!(!same, "{what} shows the change at once: {changed:?}");
    }
    assert!(!dir.join(prefs::FILE_NAME).exists() && !dir.join(view::FILE_NAME).exists(), "nothing written while open");
    press(&mut h, settings::CANCEL);
    assert!(!window_open(&h), "Cancel closes the window");
    assert_eq!(values(&h), before, "Cancel puts every setting back");
    assert_eq!(files(&dir), (prefs::ViewPrefs::default(), view::ViewPrefs::default()), "no setting is kept on Cancel");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

#[test]
fn escape_and_the_gear_close_as_cancel() {
    let dir = temp_dir("escape");
    let mut h = open_on(&dir, Section::Graphics);
    let before = values(&h);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!window_open(&h), "Esc closes the window");
    assert_eq!(values(&h), before, "Esc is Cancel");

    settings::open_at(&mut h.state_mut().state, Section::Graphics);
    h.run_steps(4);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    h.run_steps(3);
    assert!(!window_open(&h), "the gear closes the window");
    assert_eq!(values(&h), before, "the gear's close is Cancel");
    assert_eq!(view::load(&dir.join(view::FILE_NAME)).0.line_width, LineWidth::Normal, "nothing kept");
}

#[test]
fn apply_writes_moves_the_snapshot_and_keeps_the_window_open() {
    let dir = temp_dir("apply");
    let file = dir.join(view::FILE_NAME);
    let mut h = open_on(&dir, Section::Graphics);
    let apply = |h: &H| !window_button(h, settings::APPLY).accesskit_node().is_disabled();
    assert!(!apply(&h), "nothing changed: Apply has nothing to do");
    h.get_by_label("3 pt").click();
    h.run_steps(3);
    assert!(apply(&h), "a change enables Apply");
    press(&mut h, settings::APPLY);
    assert!(window_open(&h), "Apply keeps the window open");
    assert!(!apply(&h), "after Apply nothing is pending");
    assert_eq!(view::load(&file).0.line_width, LineWidth::Heavy, "kept on Apply");
    h.get_by_label("1 pt").click();
    h.run_steps(2);
    press(&mut h, settings::CANCEL);
    assert_eq!(h.state().state.line_width, LineWidth::Heavy, "Cancel goes back to the last Apply");
    assert_eq!(view::load(&file).0.line_width, LineWidth::Heavy);
}

#[test]
fn ok_writes_every_change_and_closes() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("ok");
    let mut h = open_with_notice(&dir);
    let dirty = h.state().state.history.is_dirty();
    change_every_page(&mut h, &dir);
    let changed = values(&h);
    press(&mut h, settings::OK);
    assert!(!window_open(&h), "OK closes the window");
    assert_eq!(values(&h), changed, "OK keeps every choice");
    let (p, v) = files(&dir);
    assert_eq!(
        (p.theme, p.color_vision, v.ui_scale, v.line_width, v.antialias, v.ground_shadow, v.ambient_occlusion, v.show_gizmo_names),
        (changed.theme, changed.vision, changed.ui_scale, LineWidth::Heavy, Antialias::Off, true, true, false)
    );
    assert_eq!((p.skip_tool_holders, p.ai_offline_only, p.check_for_updates), (true, true, false));
    #[cfg(target_os = "windows")]
    assert_eq!(
        (p.space_mouse_enabled, p.space_mouse_roll, p.space_mouse_speed, p.space_mouse_invert),
        (false, false, changed.space_mouse_speed, changed.space_mouse_invert),
        "the 3D mouse edits are kept on OK"
    );
    // No 3D mouse rows off Windows: the defaults are kept.
    #[cfg(not(target_os = "windows"))]
    assert_eq!(
        (p.space_mouse_enabled, p.space_mouse_roll, p.space_mouse_speed, p.space_mouse_invert),
        (true, true, 1.0, prefs::DEFAULT_SPACE_MOUSE_INVERT),
        "no 3D mouse rows off Windows: the defaults are kept on OK"
    );
    assert_eq!((p.viewport_toolbar, p.cadmpeg_path), (changed.toolbar, changed.cadmpeg));
    assert_eq!(p.mouse_mapping.as_deref(), Some("fusion"));
    assert_eq!(h.state().state.history.is_dirty(), dirty, "a setting is not an unsaved change");
}

#[test]
fn an_unchanged_window_writes_no_file() {
    let dir = temp_dir("untouched");
    let mut h = open_on(&dir, Section::Graphics);
    tab(&mut h, Section::Updates);
    press(&mut h, settings::OK);
    assert!(!dir.join(prefs::FILE_NAME).exists() && !dir.join(view::FILE_NAME).exists(), "OK: nothing to write");
    settings::open_at(&mut h.state_mut().state, Section::Graphics);
    h.run_steps(4);
    press(&mut h, settings::CANCEL);
    for _ in 0..2 {
        h.get_by_role_and_label(Role::Button, SETTINGS).click();
        h.run_steps(4);
    }
    assert!(!window_open(&h));
    assert!(!dir.join(prefs::FILE_NAME).exists() && !dir.join(view::FILE_NAME).exists(), "Cancel and the gear: nothing to write");
}

/// #4494: files written before the move show the same values in the new rows.
#[test]
fn old_files_show_the_moved_rows_with_the_same_values() {
    let dir = temp_dir("old-moved");
    std::fs::write(
        dir.join(prefs::FILE_NAME),
        r#"{"format":"camcraft-prefs/1","importToolHolders":false,"aiOfflineOnly":true}"#,
    )
    .expect("write prefs");
    std::fs::write(dir.join(view::FILE_NAME), r#"{"format":"camcraft-view/1","view":{"show_gizmo_names":false}}"#)
        .expect("write view");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.state_mut().state.load_view_from(&dir.join(view::FILE_NAME));
    h.run();
    for (section, row) in [
        (Section::Graphics, moved::SHOW_ORIGIN_NAMES),
        (Section::Tools, moved::IMPORT_HOLDERS),
        (Section::Ai, moved::OFFLINE_ONLY),
    ] {
        settings::open_at(&mut h.state_mut().state, section);
        h.run_steps(4);
        let want = if row == moved::OFFLINE_ONLY { Toggled::True } else { Toggled::False };
        assert_eq!(row_check(&h, row).accesskit_node().toggled(), Some(want), "{row}");
    }
}
