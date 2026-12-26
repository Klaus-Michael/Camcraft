//! #6717: the 3D mouse rows of the Navigation page: the switch, the roll
//! switch, the speed and the six invert rows work through the window's
//! hold like every other setting - a click shows at once, Apply and OK
//! write the per-user file, and "Restore page defaults" goes back to the
//! defaults.
//! Gate map: covers ui::egui_app::settings_navigation, ui::state_prefs,
//! ui::state_settings.
//! Provenance: our own tests over our own page; no vendor material.

use super::*;
#[cfg(target_os = "windows")]
use crate::egui_app::settings_navigation::{SPACE_MOUSE, SPACE_MOUSE_INVERT, SPACE_MOUSE_ROLL, SPACE_MOUSE_SPEED};

/// The switch: on by default, a click shows at once and waits for Apply
/// or OK, the page's reset turns it on again. Windows only: the rows
/// are drawn there, the only platform with a reader.
#[cfg(target_os = "windows")]
#[test]
fn the_3d_mouse_switch_is_kept_and_reset() {
    let dir = temp_dir("spacemouse-switch");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Navigation);
    assert!(h.state().state.space_mouse_enabled, "on by default");
    h.get_by_label(SPACE_MOUSE).click();
    h.run_steps(2);
    assert!(!h.state().state.space_mouse_enabled, "shows at once");
    assert_eq!(row_check(&h, SPACE_MOUSE).accesskit_node().toggled(), Some(Toggled::False));
    assert!(prefs::load(&file).0.space_mouse_enabled, "held until Apply or OK");
    apply(&mut h);
    assert!(!prefs::load(&file).0.space_mouse_enabled, "Apply writes it");
    press(&mut h, settings::RESET);
    assert!(h.state().state.space_mouse_enabled, "the reset is on");
    press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.space_mouse_enabled, "the reset is kept");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

/// The roll switch: on by default (the cap's Ry spins the view), a click
/// shows at once and waits for Apply or OK, the page's reset turns it on
/// again. Windows only, with the rows.
#[cfg(target_os = "windows")]
#[test]
fn the_roll_switch_is_kept_and_reset() {
    let dir = temp_dir("spacemouse-roll");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Navigation);
    assert!(h.state().state.space_mouse_roll, "on by default");
    h.get_by_label(SPACE_MOUSE_ROLL).click();
    h.run_steps(2);
    assert!(!h.state().state.space_mouse_roll, "shows at once");
    assert_eq!(row_check(&h, SPACE_MOUSE_ROLL).accesskit_node().toggled(), Some(Toggled::False));
    assert!(prefs::load(&file).0.space_mouse_roll, "held until Apply or OK");
    apply(&mut h);
    assert!(!prefs::load(&file).0.space_mouse_roll, "Apply writes it");
    press(&mut h, settings::RESET);
    assert!(h.state().state.space_mouse_roll, "the reset is on");
    press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.space_mouse_roll, "the reset is kept");
}

/// The six invert rows, the speed row and the roll row are on the page,
/// and one invert click shows at once, waits for Apply and comes back on
/// the reset. Windows only, with the rows.
#[cfg(target_os = "windows")]
#[test]
fn the_3d_mouse_rows_are_on_the_page_and_an_invert_is_kept() {
    let dir = temp_dir("spacemouse-invert");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Navigation);
    assert!(h.query_all_by_label(SPACE_MOUSE_SPEED).next().is_some(), "the speed row is drawn");
    assert!(h.query_all_by_label(SPACE_MOUSE_ROLL).next().is_some(), "the roll row is drawn");
    for name in SPACE_MOUSE_INVERT {
        assert!(h.query_all_by_label(name).next().is_some(), "the row {name:?} is drawn");
    }
    assert_eq!(
        h.state().state.space_mouse_invert,
        prefs::DEFAULT_SPACE_MOUSE_INVERT,
        "X, Y and Z inverted by default"
    );
    assert_eq!(
        h.state().state.space_mouse_invert,
        [true, true, true, false, false, false],
        "X (left/right), Y (front/back) and Z (up/down) inverted by default"
    );
    h.get_by_label(SPACE_MOUSE_INVERT[2]).click();
    h.run_steps(2);
    assert_eq!(
        h.state().state.space_mouse_invert,
        [true, true, false, false, false, false],
        "shows at once: un-inverting Z"
    );
    assert_eq!(
        prefs::load(&file).0.space_mouse_invert,
        prefs::DEFAULT_SPACE_MOUSE_INVERT,
        "held until Apply or OK"
    );
    apply(&mut h);
    assert_eq!(
        prefs::load(&file).0.space_mouse_invert,
        [true, true, false, false, false, false],
        "Apply writes it"
    );
    press(&mut h, settings::RESET);
    assert_eq!(
        h.state().state.space_mouse_invert,
        prefs::DEFAULT_SPACE_MOUSE_INVERT,
        "the reset restores the default inversions"
    );
    press(&mut h, settings::OK);
    assert_eq!(
        prefs::load(&file).0.space_mouse_invert,
        prefs::DEFAULT_SPACE_MOUSE_INVERT,
        "the reset is kept"
    );
}

/// Opt-in: writes PNGs only when `CAMCRAFT_6717_SHOTS_OUT` names a folder.
/// The before shot is the same Navigation page on `main` (no 3D mouse
/// rows); these are the after shots, with the rows on and one invert
/// toggled. Windows only, with the rows.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6717_SHOTS_OUT"]
fn render_3d_mouse_evidence_6717() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_6717_SHOTS_OUT").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let dir = temp_dir("spacemouse-shots");
    let mut h = open_on(&dir, Section::Navigation);
    h.get_by_label(SPACE_MOUSE_INVERT[5]).scroll_to_me();
    h.run_steps(2);
    h.render().expect("render").save(out.join("navigation-3d-mouse-defaults.png")).expect("save image");
    h.get_by_label(SPACE_MOUSE_INVERT[2]).click();
    h.run_steps(2);
    h.render().expect("render").save(out.join("navigation-3d-mouse-invert-toggled.png")).expect("save image");
}

/// A file that states a 3D mouse choice shows it on the page: the file's
/// speed, roll and inversions are the rows' values at the first frame.
#[test]
fn a_stated_3d_mouse_choice_loads_into_the_rows() {
    let dir = temp_dir("spacemouse-load");
    std::fs::write(
        dir.join(prefs::FILE_NAME),
        r#"{"format":"camcraft-prefs/1","spaceMouseEnabled":false,"spaceMouseRoll":false,"spaceMouseSpeed":2.5,"spaceMouseInvert":[true,false,true,false,false,true]}"#,
    )
    .expect("write prefs");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.run();
    let st = &h.state().state;
    assert!(!st.space_mouse_enabled);
    assert!(!st.space_mouse_roll);
    assert_eq!(st.space_mouse_speed, 2.5);
    assert_eq!(st.space_mouse_invert, [true, false, true, false, false, true]);
}
