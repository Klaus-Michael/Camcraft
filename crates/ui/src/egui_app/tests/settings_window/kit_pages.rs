//! #5957 part 2, slice A (and slice B, the Graphics page on the kit's segments and check boxes): the Updates, AI, Tools and import and Graphics
//! device pages draw on the kit's settings block, check box and value row.
//! Each moved check changes its setting at once, Cancel puts it back, and
//! every page fits the 1280 x 720 shell. #6721 adds the Tools and import
//! page's "Regenerate toolpaths when a linked model changes".
//! Provenance: our own tests over our own window; no vendor material.

use super::*;

/// The check box of `label` flips, and Cancel puts the setting back.
fn flips_and_cancel_restores(section: Section, label: &str, read: fn(&H) -> bool) {
    let dir = temp_dir(&format!("kit-pages-{label}"));
    let mut h = open_on(&dir, section);
    let before = read(&h);
    super::row_check(&h, label).click_accesskit();
    h.run_steps(3);
    assert_ne!(read(&h), before, "{label} changes at once");
    super::press(&mut h, settings::CANCEL);
    assert_eq!(read(&h), before, "Cancel puts {label} back");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

#[test]
fn the_updates_check_flips_and_cancel_restores_it() {
    flips_and_cancel_restores(Section::Updates, settings::CHECK_FOR_UPDATES, |h| h.state().state.check_for_updates);
}

#[test]
fn the_reopen_last_project_check_flips_and_cancel_restores_it() {
    flips_and_cancel_restores(Section::Appearance, settings::REOPEN_LAST_PROJECT, |h| h.state().state.reopen_last_project);
}

#[test]
fn the_reopen_last_project_check_is_on_by_default_and_reset_turns_it_on() {
    let dir = temp_dir("kit-pages-reopen");
    let mut h = open_on(&dir, Section::Appearance);
    let file = dir.join(prefs::FILE_NAME);
    assert_eq!(
        super::row_check(&h, settings::REOPEN_LAST_PROJECT).accesskit_node().toggled(),
        Some(Toggled::True)
    );
    super::row_check(&h, settings::REOPEN_LAST_PROJECT).click_accesskit();
    h.run_steps(3);
    assert!(!h.state().state.reopen_last_project);
    super::press(&mut h, settings::OK);
    assert!(!prefs::load(&file).0.reopen_last_project, "OK keeps it off");
    let mut h = open_on(&dir, Section::Appearance);
    assert!(!h.state().state.reopen_last_project, "read back at the next start");
    super::press(&mut h, settings::RESET);
    assert!(h.state().state.reopen_last_project, "the page default is on");
    super::press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.reopen_last_project);
}

#[test]
fn the_ai_check_flips_and_cancel_restores_it() {
    flips_and_cancel_restores(Section::Ai, moved::OFFLINE_ONLY, |h| h.state().state.ai_chat.offline_only);
}

#[test]
fn the_holders_check_flips_and_cancel_restores_it() {
    flips_and_cancel_restores(Section::Tools, moved::IMPORT_HOLDERS, |h| h.state().state.import_tool_holders);
}

#[test]
fn the_device_page_shows_its_three_rows_read_only() {
    let dir = temp_dir("kit-pages-device");
    let h = open_on(&dir, Section::Device);
    for label in [settings::ADAPTER, settings::BACKEND, settings::SAMPLES] {
        assert!(h.query_by_label(label).is_some(), "the {label} row is drawn");
    }
}

#[test]
fn the_kit_pages_fit_the_shell() {
    let dir = temp_dir("kit-pages-fit");
    let mut h = open_on(&dir, Section::Updates);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    for section in [Section::Updates, Section::Ai, Section::Tools, Section::Device, Section::Graphics] {
        super::tab(&mut h, section);
        h.run_steps(2);
        for button in [settings::OK, settings::CANCEL, settings::APPLY] {
            let r = window_button(&h, button).rect();
            assert!(screen.contains_rect(r), "{button} stays reachable on {:?}: {r:?}", section.label());
        }
    }
}

/// #6721: "Regenerate toolpaths when a linked model changes" is off at
/// first, flips, Cancel puts it back, OK keeps it in `prefs.json`, and
/// Restore page defaults turns it off again.
#[test]
fn the_regenerate_linked_check_flips_and_cancel_restores_it() {
    flips_and_cancel_restores(Section::Tools, moved::REGENERATE_LINKED, |h| h.state().state.regenerate_linked);
}

#[test]
fn the_regenerate_linked_check_is_kept_on_ok_and_reset_turns_it_off() {
    let dir = temp_dir("kit-pages-regen-linked");
    let mut h = open_on(&dir, Section::Tools);
    let file = dir.join(prefs::FILE_NAME);
    assert_eq!(super::row_check(&h, moved::REGENERATE_LINKED).accesskit_node().toggled(), Some(Toggled::False));
    super::row_check(&h, moved::REGENERATE_LINKED).click_accesskit();
    h.run_steps(3);
    assert!(h.state().state.regenerate_linked);
    assert!(!prefs::load(&file).0.regenerate_linked, "held until OK");
    super::press(&mut h, settings::OK);
    assert!(prefs::load(&file).0.regenerate_linked, "OK keeps it");
    let mut h = open_on(&dir, Section::Tools);
    assert!(h.state().state.regenerate_linked, "read back at the next start");
    super::press(&mut h, settings::RESET);
    assert!(!h.state().state.regenerate_linked, "the page default is off");
    super::press(&mut h, settings::OK);
    assert!(!prefs::load(&file).0.regenerate_linked);
}

/// Slice B: Apply keeps an unsaved Graphics change (a segment and a check
/// box) and moves the snapshot; a later change goes back on Cancel, the
/// applied one stays.
#[test]
fn graphics_apply_keeps_the_change_and_cancel_restores_only_the_later_one() {
    let dir = temp_dir("kit-pages-graphics-apply");
    let file = dir.join(camcraft_app::view::FILE_NAME);
    let mut h = open_on(&dir, Section::Graphics);
    h.get_by_label("Quality").click();
    h.run_steps(3);
    super::press(&mut h, settings::APPLY);
    let kept = camcraft_app::view::load(&file).0;
    assert!(kept.ground_shadow && kept.ambient_occlusion, "Apply writes the preset");
    super::row_check(&h, crate::egui_app::settings_graphics::GROUND_SHADOW).click_accesskit();
    h.run_steps(3);
    assert!(!h.state().state.ground_shadow, "the later change shows at once");
    super::press(&mut h, settings::CANCEL);
    let st = &h.state().state;
    assert!(st.ground_shadow && st.ambient_occlusion, "Cancel goes back to the applied preset");
}
