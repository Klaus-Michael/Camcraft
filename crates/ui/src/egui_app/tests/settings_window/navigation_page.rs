//! #7549: the Navigation page. A mouse mapping picked in the list works at
//! once, waits for Apply or OK before the per-user file takes it, and
//! "Restore page defaults" goes back to the default mapping. An id that this
//! build does not know is the default, and the start status names it.
//! Gate map: covers ui::egui_app::settings_navigation, ui::egui_app::settings_window.
//! Provenance: our own tests over our own page; no vendor material.

use super::snapshot::pick;
use super::*;
use crate::egui_app::nav_presets::{self, DEFAULT_PRESET};
use crate::egui_app::settings_navigation::{MOUSE_MAPPING, REVERSE_ZOOM, SMOOTH_ZOOM, WHEEL_SPEED, ZOOM_TO_CURSOR};
use camcraft_app::prefs::WheelPrefs;

fn label(id: &str) -> &'static str {
    nav_presets::preset(Some(id)).label
}

#[test]
fn a_mapping_is_kept_on_apply_and_the_reset_brings_the_default_back() {
    let dir = temp_dir("mapping");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Navigation);
    assert_eq!(combo_value(&h, MOUSE_MAPPING).as_deref(), Some(label(DEFAULT_PRESET)), "the default shows first");
    pick(&mut h, MOUSE_MAPPING, label("blender"));
    assert_eq!(combo_value(&h, MOUSE_MAPPING).as_deref(), Some(label("blender")));
    assert_eq!(h.state().state.mouse_mapping.as_deref(), Some("blender"), "in force at once");
    assert_eq!(prefs::load(&file).0.mouse_mapping, None, "held until Apply or OK");
    apply(&mut h);
    assert_eq!(prefs::load(&file).0.mouse_mapping.as_deref(), Some("blender"), "Apply writes it");
    press(&mut h, settings::RESET);
    assert_eq!(h.state().state.mouse_mapping, None, "the reset is the default mapping");
    press(&mut h, settings::OK);
    assert_eq!(prefs::load(&file).0.mouse_mapping, None, "the reset is kept");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

/// #7558: the wheel edits through the page: three checkboxes and the speed
/// slider (a click on its track moves it off 1.00).
pub(super) fn wheel_edits(h: &mut H) {
    for label in [REVERSE_ZOOM, ZOOM_TO_CURSOR, SMOOTH_ZOOM] {
        row_check(h, label).click();
        h.run_steps(2);
    }
    h.get_by_role_and_label(Role::Slider, WHEEL_SPEED).click();
    h.run_steps(2);
}

/// #7558: the four wheel settings are kept on Apply, and the reset brings the defaults back.
#[test]
fn the_wheel_settings_are_kept_on_apply_and_reset_to_defaults() {
    let dir = temp_dir("wheel");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Navigation);
    wheel_edits(&mut h);
    let changed = h.state().state.wheel.clone();
    assert_ne!(changed, WheelPrefs::default(), "the edits moved the settings");
    assert_eq!(prefs::load(&file).0.wheel, WheelPrefs::default(), "held until Apply or OK");
    apply(&mut h);
    assert_eq!(prefs::load(&file).0.wheel, changed, "Apply writes it");
    press(&mut h, settings::RESET);
    assert_eq!(h.state().state.wheel, WheelPrefs::default(), "the reset is the default");
    press(&mut h, settings::OK);
    assert_eq!(prefs::load(&file).0.wheel, WheelPrefs::default(), "the reset is kept");
}

/// #7558: choosing a mapping sets the wheel's reverse direction to that mapping's value.
#[test]
fn choosing_solidworks_turns_reverse_zoom_on_and_another_mapping_turns_it_off() {
    let dir = temp_dir("wheel-mapping");
    let mut h = open_on(&dir, Section::Navigation);
    pick(&mut h, MOUSE_MAPPING, label("solidworks"));
    assert!(h.state().state.wheel.zoom_reverse, "SolidWorks turns reverse zoom on");
    pick(&mut h, MOUSE_MAPPING, label("fusion"));
    assert!(!h.state().state.wheel.zoom_reverse, "another mapping turns reverse zoom off");
}

#[test]
fn an_unknown_mapping_in_the_file_is_the_default_and_is_named() {
    let dir = temp_dir("mapping-unknown");
    let file = dir.join(prefs::FILE_NAME);
    std::fs::write(&file, r#"{"format":"camcraft-prefs/1","mouseMapping":"no-such-mapping"}"#).expect("write prefs");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(file);
    let st = &h.state().state;
    assert_eq!(st.mouse_mapping, None);
    assert!(st.status.contains("no-such-mapping"), "the status names it: {}", st.status);
}

/// Opt-in: writes PNGs only when `CAMCRAFT_7549_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7549_SHOTS_OUT"]
fn render_mouse_mapping_evidence_7549() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7549_SHOTS_OUT").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let dir = temp_dir("mapping-shots");
    let mut h = open_on(&dir, Section::Navigation);
    h.render().expect("render").save(out.join("after-navigation-page.png")).expect("save image");
    h.get_by_role_and_label(Role::ComboBox, MOUSE_MAPPING).click();
    h.run_steps(2);
    h.render().expect("render").save(out.join("after-mapping-list.png")).expect("save image");
    h.get_by_label(label("fusion")).click();
    h.run_steps(3);
    h.render().expect("render").save(out.join("after-fusion-picked.png")).expect("save image");
}

/// Opt-in: writes PNGs only when `CAMCRAFT_7558_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7558_SHOTS_OUT"]
fn render_wheel_settings_evidence_7558() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7558_SHOTS_OUT").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let dir = temp_dir("wheel-shots");
    let mut h = open_on(&dir, Section::Navigation);
    h.render().expect("render").save(out.join("navigation-wheel-defaults.png")).expect("save image");
    h.get_by_label(REVERSE_ZOOM).click();
    h.run_steps(2);
    // The speed is set at once for the picture (a slider click lands off 2.00).
    h.state_mut().state.wheel.wheel_zoom_speed = 2.0;
    h.run_steps(3);
    h.render().expect("render").save(out.join("navigation-wheel-reverse-speed-2.png")).expect("save image");
}

/// #7558: a file that names SolidWorks and no wheel key does not turn reverse zoom on at load.
#[test]
fn a_solidworks_mapping_in_the_file_does_not_turn_reverse_on_at_load() {
    let dir = temp_dir("wheel-load");
    let file = dir.join(prefs::FILE_NAME);
    std::fs::write(&file, r#"{"format":"camcraft-prefs/1","mouseMapping":"solidworks"}"#).expect("write prefs");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(file);
    let st = &h.state().state;
    assert_eq!(st.mouse_mapping.as_deref(), Some("solidworks"), "the mapping loads");
    assert!(!st.wheel.zoom_reverse, "reverse zoom is set only when the person chooses the mapping");
}
