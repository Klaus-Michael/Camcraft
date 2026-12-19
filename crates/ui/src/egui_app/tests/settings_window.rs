//! #4493: the Settings window. It opens from the ribbon's Settings button
//! and from the menu bar's "Settings…" row; an old `prefs.json` /
//! `view.json` shows the same values as before. #4494: the moved rows -
//! "Show origin names", "Import tool holders" and "Offline only" - work
//! the same way from their new sections. #5957: the window is the kit's
//! Preferences window: a choice shows at once, Apply and OK write it to
//! the per-user file, "Restore page defaults" restores the page shown.
//! Gate map: covers ui::egui_app::settings_window, ui::egui_app::settings_drop,
//! ui::egui_app::settings_moved, ui::egui_app::settings_planner, ui::egui_app::settings_about, ui::state_prefs, ui::state_view.
//! Provenance: our own tests over our own window; no vendor material.

use std::path::PathBuf;

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::view::{self, Antialias, LineWidth};
use camcraft_app::prefs;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

use super::super::settings_drop::SETTINGS;
use super::super::settings_moved as moved;
use super::super::settings_window::{self as settings, Section};
use super::*;

type H = Harness<'static, ShellUi>;

/// Put the house look back for the frames of the next test.
struct RestoreDark;

impl Drop for RestoreDark {
    fn drop(&mut self) {
        theme::set_current(&theme::Tokens::DARK);
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-settings-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

/// The control drawn on the same row as `label` (a check box of `check_row`).
pub(super) fn row_check<'a>(h: &'a H, label: &str) -> egui_kittest::Node<'a> {
    let lab = h.get_by_label(label).rect();
    h.query_all_by(move |n| n.role() == Role::CheckBox)
        .find(|n| {
            let c = n.rect().center().y;
            c >= lab.top() - 2.0 && c <= lab.bottom() + 2.0
        })
        .expect("a check box on the label's row")
}

/// The kit's window is up: its footer's OK button is drawn.
pub(super) fn window_open(h: &H) -> bool {
    h.query_by_role_and_label(Role::Button, settings::OK).is_some()
}

/// The window's button `label` (OK, Cancel, Apply, Restore page defaults,
/// a page tab): the one inside the kit's window, as a page of the shell
/// can hold a button of the same name.
pub(super) fn window_button<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    // The kit's window is the top layer: a page button under it (the
    // Properties pane's Apply) comes first in the tree.
    let window = solidcraft_ui_registry::rect_of("settings:window");
    // While the UI zoom changes, the published window and the nodes can be
    // a frame apart: then the last node (the top layer) is the window's.
    h.query_all_by_role_and_label(Role::Button, label)
        .rfind(|n| window.is_none_or(|w| w.expand(1.0).contains_rect(n.rect())))
        .or_else(|| h.query_all_by_role_and_label(Role::Button, label).next_back())
        .unwrap_or_else(|| panic!("the window's {label} button"))
}

/// Press a footer button (OK, Cancel, Apply) or Restore page defaults.
pub(super) fn press(h: &mut H, button: &str) {
    // Through AccessKit: the harness's pointer misses under a UI zoom.
    window_button(h, button).click_accesskit();
    h.run_steps(3);
}

/// Press Apply: the per-user files take the window's changes.
pub(super) fn apply(h: &mut H) {
    press(h, settings::APPLY);
}

/// Show `section` through its tab in the kit's page list.
pub(super) fn tab(h: &mut H, section: Section) {
    window_button(h, section.label()).click_accesskit();
    h.run_steps(2);
}

fn combo_value(h: &H, label: &str) -> Option<String> {
    h.get_by_role_and_label(Role::ComboBox, label).accesskit_node().value()
}

/// A shell with both per-user files in `dir`, the window open on `section`.
pub(super) fn open_on(dir: &std::path::Path, section: Section) -> H {
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.state_mut().state.view_store = Some(dir.join(view::FILE_NAME));
    h.run();
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    tab(&mut h, section);
    h
}

#[test]
fn the_settings_button_opens_and_closes_the_window() {
    let mut h = shell_harness();
    h.run();
    assert!(!window_open(&h), "closed on a fresh state");
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    assert!(h.state().state.settings.open);
    assert!(window_open(&h), "the button opens the window");
    for s in Section::ALL {
        assert!(h.query_by_role_and_label(Role::Button, s.label()).is_some(), "page tab {:?}", s.label());
    }
    for button in [settings::OK, settings::CANCEL, settings::APPLY, settings::RESET] {
        window_button(&h, button);
    }
    assert!(
        h.query_by_role_and_label(Role::MenuItem, settings::CHECK_FOR_UPDATES).is_none(),
        "the one-row dropdown is gone"
    );
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    assert!(!window_open(&h), "a second press closes the window");
    assert!(h.state().state.pending.is_empty(), "opening the window is view state, never a command");
}

#[test]
fn the_menu_bar_settings_row_opens_the_window() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, "File menu").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Settings\u{2026}").click();
    h.run_steps(2);
    assert!(h.state().state.settings.open);
    assert!(window_open(&h), "File > Settings… opens the window");
}

#[test]
fn layout_window_about() {
    let mut h = shell_harness();
    h.run();
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    h.run_steps(4);
    tab(&mut h, Section::About);
    h.run_steps(1);
    assert!(window_open(&h));
    assert_eq!(h.state().state.settings.section, Section::About as usize);
    h.get_by_label("Maintainer / Creator");
    h.get_by_label("CamCraft turns 3D models and 2D sketches into G-code for CNC mills.");
    h.get_by_label("CamCraft is independent of Autodesk, which owns the HSMWorks trademark.");
    for value in [crate::build_info::VERSION, crate::build_info::BUILT_UTC, crate::build_info::SOURCE_SHA] {
        h.get_by_label(value);
    }

    let first_contributor = h.query_all_by_role(Role::Link)
        .filter_map(|node| node.accesskit_node().label())
        .find(|label| label.starts_with('@') && label != "@NeoTech")
        .expect("the embedded list has a contributor link");
    let contributor_url = format!("https://github.com/{}", first_contributor.trim_start_matches('@'));
    for (label, url) in [
        ("@NeoTech", "https://github.com/NeoTech"),
        ("CamCraft on GitHub", "https://github.com/NeoTech/Camcraft"),
        ("Third-party notices", "https://github.com/NeoTech/Camcraft/blob/main/assets/ui/LICENSES.md"),
        ("CamCraft licence", "https://github.com/NeoTech/Camcraft/blob/main/LICENSE"),
        (first_contributor.as_str(), contributor_url.as_str()),
    ] {
        let link = h.get_by_role_and_label(Role::Link, label);
        assert!(!link.accesskit_node().is_disabled(), "{label} is enabled");
        link.click_accesskit();
        h.step();
        assert!(h.output().platform_output.commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::OpenUrl(link) if link.url == url)
        }), "{label} opens {url}");
    }
}

#[test]
fn appearance_picks_show_at_once_are_kept_on_apply_and_reset() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("look");
    let mut h = open_on(&dir, Section::Appearance);
    assert_eq!(combo_value(&h, settings::THEME).as_deref(), Some("Dark"));
    h.get_by_role_and_label(Role::ComboBox, settings::COLOR_VISION).click();
    h.run();
    h.get_by_label(ColorVision::Protan.label()).click();
    h.run_steps(3);
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Protan, "shown at once");
    assert_ne!(prefs::load(&dir.join(prefs::FILE_NAME)).0.color_vision, ColorVision::Protan, "held until Apply");
    h.get_by_role_and_label(Role::ComboBox, settings::THEME).click();
    h.run();
    h.get_by_label("Light").click();
    h.run_steps(3);
    let light = ThemeRef::Named("light".into());
    assert_eq!(theme_of(&h.state().state.session_prefs), light);
    press(&mut h, settings::APPLY);
    assert_eq!(prefs::load(&dir.join(prefs::FILE_NAME)).0.theme, light, "kept on Apply");
    assert!(h.state().state.settings.open, "Apply keeps the window open");
    press(&mut h, settings::RESET);
    press(&mut h, settings::OK);
    assert!(!window_open(&h), "OK closes the window");
    assert_eq!(theme_of(&h.state().state.session_prefs), ThemeRef::Dark);
    assert_eq!(color_vision_of(&h.state().state.session_prefs), ColorVision::Off);
    let saved = prefs::load(&dir.join(prefs::FILE_NAME)).0;
    assert_eq!((saved.theme, saved.color_vision), (ThemeRef::Dark, ColorVision::Off));
}

#[test]
fn graphics_reset_restores_the_line_width_and_the_antialiasing() {
    let dir = temp_dir("gfx");
    let file = dir.join(view::FILE_NAME);
    let mut h = open_on(&dir, Section::Graphics);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    h.get_by_label("Off").click();
    h.run_steps(2);
    assert_eq!((h.state().state.line_width, h.state().state.antialias), (LineWidth::Heavy, Antialias::Off));
    press(&mut h, settings::APPLY);
    assert_eq!(view::load(&file).0.line_width, LineWidth::Heavy);
    press(&mut h, settings::RESET);
    assert_eq!((h.state().state.line_width, h.state().state.antialias), (LineWidth::Normal, Antialias::X4));
    press(&mut h, settings::OK);
    let saved = view::load(&file).0;
    assert_eq!((saved.line_width, saved.antialias), (LineWidth::Normal, Antialias::X4), "the reset is kept");
}

#[test]
fn graphics_reset_uses_the_highest_offered_count_without_4x() {
    let dir = temp_dir("gfx-no-4x");
    let file = dir.join(view::FILE_NAME);
    let mut h = open_on(&dir, Section::Graphics);
    h.state_mut().state.samples_offered = vec![1, 2];
    h.run_steps(2);
    h.get_by_label("3 pt").click();
    h.run_steps(2);
    h.get_by_label("Off").click();
    h.run_steps(2);
    assert_eq!((h.state().state.line_width, h.state().state.antialias), (LineWidth::Heavy, Antialias::Off));

    press(&mut h, settings::RESET);
    assert_eq!((h.state().state.line_width, h.state().state.antialias), (LineWidth::Normal, Antialias::X2));
    press(&mut h, settings::OK);
    let saved = view::load(&file).0;
    assert_eq!((saved.line_width, saved.antialias), (LineWidth::Normal, Antialias::X2), "the reset is kept");
}

#[test]
fn the_graphics_device_section_is_read_only() {
    let dir = temp_dir("device");
    let mut h = open_on(&dir, Section::Device);
    // Headless: no graphics device is in use.
    assert_eq!(h.query_all_by_label("Not known").count(), 2, "adapter and backend");
    assert!(h.query_by_label("1, 4").is_some(), "the headless sample counts");
    h.state_mut().state.gpu_line = Some("gpu: adapter \"Test GPU\" via Metal".into());
    h.state_mut().state.samples_offered = vec![1, 2, 4];
    h.run_steps(2);
    for label in [settings::ADAPTER, settings::BACKEND, settings::SAMPLES, "Test GPU", "Metal", "1, 2, 4"] {
        assert!(h.query_by_label(label).is_some(), "row {label:?}");
    }
    press(&mut h, settings::RESET);
    let apply = window_button(&h, settings::APPLY);
    assert!(apply.accesskit_node().is_disabled(), "nothing to reset: Apply has nothing to do");
}

#[test]
fn updates_reset_turns_the_check_on_again() {
    let dir = temp_dir("updates");
    let mut h = open_on(&dir, Section::Updates);
    h.get_by_label(settings::CHECK_FOR_UPDATES).click();
    h.run_steps(2);
    assert!(!h.state().state.check_for_updates);
    assert_eq!(row_check(&h, settings::CHECK_FOR_UPDATES).accesskit_node().toggled(), Some(Toggled::False));
    press(&mut h, settings::RESET);
    assert!(h.state().state.check_for_updates);
    press(&mut h, settings::OK);
    assert!(prefs::load(&dir.join(prefs::FILE_NAME)).0.check_for_updates, "the reset is kept");
}

#[test]
fn old_prefs_and_view_files_load_with_the_same_values() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("old");
    // Files as the build before #4493 wrote them: same formats, same keys.
    std::fs::write(
        dir.join(prefs::FILE_NAME),
        r#"{"format":"camcraft-prefs/1","colorVision":"protan","checkForUpdates":false}"#,
    )
    .expect("write prefs");
    std::fs::write(
        dir.join(view::FILE_NAME),
        r#"{"format":"camcraft-view/1","view":{"line_width":"2","antialias":"Off"}}"#,
    )
    .expect("write view");
    let mut h = shell_harness();
    h.state_mut().state.load_prefs_from(dir.join(prefs::FILE_NAME));
    h.state_mut().state.load_view_from(&dir.join(view::FILE_NAME));
    h.run();
    let st = &h.state().state;
    assert_eq!(color_vision_of(&st.session_prefs), ColorVision::Protan);
    assert!(!st.check_for_updates);
    assert_eq!((st.line_width, st.antialias), (LineWidth::Bold, Antialias::Off));
    h.get_by_role_and_label(Role::Button, SETTINGS).click();
    // The window is centred: let its sizing pass settle before a click.
    h.run_steps(4);
    assert_eq!(combo_value(&h, settings::COLOR_VISION).as_deref(), Some(ColorVision::Protan.label()));
    tab(&mut h, Section::Graphics);
    assert_eq!(h.get_by_label("2 pt").accesskit_node().toggled(), Some(Toggled::True));
    assert_eq!(h.get_by_label("Off").accesskit_node().toggled(), Some(Toggled::True));
    tab(&mut h, Section::Updates);
    assert_eq!(row_check(&h, settings::CHECK_FOR_UPDATES).accesskit_node().toggled(), Some(Toggled::False));
}

/// #4494: "Show origin names" is a Graphics row. A click shows at once, is
/// kept in `view.json` on Apply, and the page's reset turns it on again.
#[test]
fn graphics_origin_names_row_is_kept_and_reset() {
    let dir = temp_dir("names");
    let file = dir.join(view::FILE_NAME);
    let mut h = open_on(&dir, Section::Graphics);
    assert_eq!(row_check(&h, moved::SHOW_ORIGIN_NAMES).accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label(moved::SHOW_ORIGIN_NAMES).click();
    h.run_steps(2);
    assert!(!h.state().state.show_gizmo_names);
    press(&mut h, settings::APPLY);
    assert!(!view::load(&file).0.show_gizmo_names, "kept on Apply");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
    press(&mut h, settings::RESET);
    assert!(h.state().state.show_gizmo_names);
    press(&mut h, settings::APPLY);
    assert!(view::load(&file).0.show_gizmo_names, "the reset is kept");
}

/// #4494: "Import tool holders" (Tools and import) and "Offline only" (AI)
/// show at once, are kept in `prefs.json` on Apply and have a reset each.
#[test]
fn tools_and_ai_rows_are_kept_on_apply_and_reset() {
    let dir = temp_dir("tools-ai");
    let file = dir.join(prefs::FILE_NAME);
    let mut h = open_on(&dir, Section::Tools);
    let dirty = h.state().state.history.is_dirty();
    assert_eq!(row_check(&h, moved::IMPORT_HOLDERS).accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label(moved::IMPORT_HOLDERS).click();
    h.run_steps(2);
    assert!(!h.state().state.import_tool_holders);
    press(&mut h, settings::APPLY);
    assert!(prefs::load(&file).0.skip_tool_holders, "kept on Apply");
    press(&mut h, settings::RESET);
    assert!(h.state().state.import_tool_holders);
    press(&mut h, settings::APPLY);
    assert!(!prefs::load(&file).0.skip_tool_holders, "the reset is kept");

    tab(&mut h, Section::Ai);
    assert_eq!(row_check(&h, moved::OFFLINE_ONLY).accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_label(moved::OFFLINE_ONLY).click();
    h.run_steps(2);
    assert!(h.state().state.ai_chat.offline_only);
    press(&mut h, settings::APPLY);
    assert!(prefs::load(&file).0.ai_offline_only, "kept on Apply");
    press(&mut h, settings::RESET);
    assert!(!h.state().state.ai_chat.offline_only);
    press(&mut h, settings::OK);
    assert!(!prefs::load(&file).0.ai_offline_only, "the reset is kept");
    assert_eq!(h.state().state.history.is_dirty(), dirty, "a setting is not an unsaved change");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

#[cfg(not(target_arch = "wasm32"))]
#[path = "settings_window/cadmpeg_row.rs"]
mod cadmpeg_row;
// #5957: OK / Cancel / Apply over the snapshot, and the search.
#[path = "settings_window/snapshot.rs"]
mod snapshot;
#[path = "settings_window/search.rs"]
mod search;
#[path = "settings_window/failures.rs"]
mod failures;
#[path = "settings_window/kit_pages.rs"]
mod kit_pages;
#[path = "settings_window/planner_row.rs"]
mod planner_row;
#[path = "settings_window/toolbar_page.rs"]
mod toolbar_page;
// #7549: the mouse mapping row.
#[path = "settings_window/navigation_page.rs"]
mod navigation_page;
// #6717: the 3D mouse rows.
#[path = "settings_window/space_mouse_page.rs"]
mod space_mouse_page;
