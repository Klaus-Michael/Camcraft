//! #5962 / #5546: the next-step button of the machine library ("Use for
//! <setup>", with a machine selected) on every kit theme. The
//! button takes the kit's primary look, so its ink and fill come from the
//! kit palette of the theme (`form_primary_fill`, `on_accent`). Every kit
//! built-in theme reads the label at the body tier, at rest and hovered; a
//! theme that CamCraft corrects (`KIT_COLOUR_FIXES`) is corrected there, not
//! at the button. A theme with no correction draws exactly as the kit
//! ships it.
//! Gate map: pins the label contrast of the next-step button per kit theme.
//! Provenance: our own test, specced from the kit's public theme list.

use super::machines_edit::paint_of;
use super::machines_pane::{harness_with_user_dir, open_machines};
use crate::egui_app::machines_pane::USE_FOR_SETUP;
use super::*;
use crate::egui_app::theme_files;

#[test]
fn the_next_step_label_reads_at_the_body_tier_on_every_kit_theme() {
    theme_files::install();
    let mut h = harness_with_user_dir(None);
    h.run_steps(10);
    open_machines(&mut h);
    assert!(theme_files::kit_themes().len() >= 24, "the kit themes are installed");
    let lathe = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().position(|e| e.name == "Lathe")).expect("listed");
    let mut low = Vec::new();
    for k in theme_files::kit_themes() {
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(k.id.clone()));
        h.state_mut().state.machines_pane.selected = Some(lathe);
        h.run_steps(4);
        assert!(theme::current() == k.tokens, "the frame is painted in the {} theme", k.id);
        let rest = paint_of(&h, USE_FOR_SETUP);
        h.get_by_label(USE_FOR_SETUP).hover();
        h.run_steps(3);
        let hovered = paint_of(&h, USE_FOR_SETUP);
        h.event(egui::Event::PointerGone); // the next theme starts at rest
        h.run_steps(2);
        for (state, (ink, fill)) in [("rest", rest), ("hover", hovered)] {
            let r = crate::egui_app::contrast::ratio(ink, fill);
            eprintln!("kit theme {} {state}: next step {r:.2}:1", k.id);
            if r < crate::egui_app::contrast::BODY {
                low.push(format!("{} {state} {r:.2}:1", k.id));
            }
        }
    }
    assert!(low.is_empty(), "kit themes under the body tier: {low:?}");
}

/// A kit theme with no entry in `KIT_COLOUR_FIXES` has the tokens that the
/// kit's own file gives it, unchanged.
#[test]
fn a_kit_theme_with_no_correction_keeps_its_tokens() {
    theme_files::install();
    let mut checked = 0;
    for &(id, text) in solidcraft_look::themes::BUILTIN {
        if ["solarized-light", "solarized-dark"].contains(&id) {
            continue;
        }
        let Some(k) = theme_files::kit_theme(id) else { continue };
        // CamCraft draws its own icons, so the kit's icon table is dropped, as in `read_builtins`.
        let mut value: serde_json::Value = serde_json::from_str(text).expect("theme json");
        if let Some(top) = value.as_object_mut() {
            top.remove("icon_palette");
        }
        let plain = value.to_string();
        let Ok(mut files) = solidcraft_ui_kit::theme_files::read_builtin(&[(id, plain.as_str())]) else { continue };
        let Some(file) = files.pop() else { continue };
        let raw = theme_files::from_kit(&solidcraft_ui_kit::theme_files::resolve(&file), id).expect("raw table");
        assert!(raw == k.tokens, "{id}: the tokens changed without a correction");
        checked += 1;
    }
    assert!(checked >= 10, "most kit themes were compared: {checked}");
}

/// The library never shows two highlighted buttons: with a machine selected,
/// "Use for <setup>" is the one; with none selected, or when a search finds
/// nothing, no button is. "New..." is a menu and stays plain.
#[test]
fn the_library_never_highlights_two_buttons() {
    use crate::egui_app::machines_window::library::EDIT;
    let mut h = harness_with_user_dir(None);
    h.run_steps(10);
    open_machines(&mut h);
    let lathe = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().position(|e| e.name == "Lathe")).expect("listed");
    let others = ["New...", "Duplicate", EDIT, "Load other..."];
    let fills = |h: &Harness<'static, ShellUi>| -> Vec<(String, egui::Color32)> {
        let all = [USE_FOR_SETUP, "New...", "Duplicate", EDIT, "Load other..."];
        all.iter().map(|l| ((*l).to_owned(), paint_of(h, l).1)).collect()
    };
    h.state_mut().state.machines_pane.selected = Some(lathe);
    h.run_steps(4);
    let selected = fills(&h);
    let primary = selected[0].1;
    let lit = |v: &[(String, egui::Color32)]| v.iter().filter(|(_, f)| *f == primary).map(|(l, _)| l.clone()).collect::<Vec<String>>();
    assert_eq!(lit(&selected), vec![USE_FOR_SETUP.to_owned()], "one selected: only the primary action is lit");
    assert!(others.iter().all(|o| !lit(&selected).iter().any(|l| l == o)));

    h.state_mut().state.machines_pane.selected = None;
    h.run_steps(4);
    assert!(lit(&fills(&h)).is_empty(), "none selected: no button is lit");

    h.state_mut().state.machines_pane.browse.query = "no such machine 6570".to_owned();
    h.state_mut().state.machines_pane.selected = Some(lathe);
    h.run_steps(5);
    assert!(h.state().state.machines_pane.selected.is_none(), "the empty list drops the selection");
    assert!(lit(&fills(&h)).is_empty(), "an empty list: no button is lit");
}
