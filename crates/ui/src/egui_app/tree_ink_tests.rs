//! #506: the browser tree's row ink reads on the ground it is painted on.
//! Since #5952 the kit Browser draws the rows in the kit's inks; the row
//! glyph CamCraft paints into the kit's icon slot takes the same tiers
//! (`browser_kit::glyph_ink`), measured here against the kit's grounds with
//! the WCAG floors `contrast::readable` holds the theme table to; and the
//! egui context a theme is applied to carries that table in BOTH of its
//! theme slots, so the panel the tree sits on is the table's own fill.
//! Provenance: our own tests over our own palettes and the kit's tokens.

use super::browser_kit::glyph_ink;
use super::contrast;
use super::theme::{self, Tokens};

const THEMES: [(&str, Tokens); 2] = [("dark", Tokens::DARK), ("light", Tokens::LIGHT)];

#[test]
fn tree_row_ink_clears_body_contrast_on_every_row_ground() {
    let ctx = egui::Context::default();
    for (name, dark) in [("dark", true), ("light", false)] {
        let _theme = KitTheme::set(dark);
        let t = solidcraft_theme::Tokens::get();
        let accent = solidcraft_theme::TabAccent::current(&ctx);
        for (ground, bg) in [("panel", t.panel), ("hover", t.hover)] {
            let body = contrast::ratio(glyph_ink(&ctx, false, false), bg);
            assert!(body >= contrast::BODY, "{name}: a row glyph on the kit {ground} reads {body:.2}:1");
            let dim = contrast::ratio(glyph_ink(&ctx, false, true), bg);
            assert!(dim >= contrast::DIM, "{name}: a hidden row glyph on the kit {ground} reads {dim:.2}:1");
        }
        // The selected row's glyph (an icon mark: the 3:1 tier) on the
        // kit's selection grounds, hidden or not.
        for (ground, bg) in [("selected_bg", t.selected_bg), ("accent_soft", accent.soft)] {
            for hidden in [false, true] {
                let r = contrast::ratio(glyph_ink(&ctx, true, hidden), bg);
                assert!(r >= contrast::DIM, "{name}: a selected glyph (hidden={hidden}) on the kit {ground} reads {r:.2}:1");
            }
        }
    }
}

/// Puts the kit's theme (a per-thread state) to one appearance and back.
struct KitTheme(bool);

impl KitTheme {
    fn set(dark: bool) -> Self {
        let before = solidcraft_theme::is_dark();
        solidcraft_theme::set_dark(dark);
        Self(before)
    }
}

impl Drop for KitTheme {
    fn drop(&mut self) {
        solidcraft_theme::set_dark(self.0);
    }
}

/// The glyph takes the kit row's label tiers: body text, dim when hidden,
/// the selection's accent ink when selected (hidden or not).
#[test]
fn tree_row_glyph_takes_the_kit_label_tiers() {
    let ctx = egui::Context::default();
    let t = solidcraft_theme::Tokens::get();
    assert_eq!(glyph_ink(&ctx, false, false), t.text);
    assert_eq!(glyph_ink(&ctx, false, true), t.text_dim);
    let accent = solidcraft_theme::TabAccent::current(&ctx).ink;
    assert_eq!(glyph_ink(&ctx, true, false), accent);
    assert_eq!(glyph_ink(&ctx, true, true), accent);
}

/// #5887 on the kit row (#5952): a failed row keeps its error mark and its
/// "Show <name> in Issues" action on the selection band too, so the
/// refusal never hides behind the selection.
#[test]
fn a_failed_row_keeps_its_error_mark_and_action_when_selected() {
    use std::collections::HashMap;

    use solidcraft_ui_kit::browser::BrowserState;
    use egui_kittest::kittest::Queryable;

    use super::browser_kit::{self, show_issues_label};
    use super::browser_tree::Leaf;
    use super::tree_rows::{Kind, Row};
    use crate::operation_state::Word;
    let rows = vec![Row {
        label: "Op".into(),
        suffix: String::new(),
        kind: Kind::Op,
        icon: None,
        state: Some(super::tree_state::row_state(Word::Failed, "2D Contour")),
        live: None, mark: None,
        selected: true,
        hidden: false,
        depth: 1,
    }];
    let leaves = vec![Leaf::Op("Op".into())];
    let key = browser_kit::keys(&rows, &leaves).pop().expect("row key");
    let mut h = super::test_harness::Harness::builder().with_size(egui::Vec2::new(260.0, 80.0)).build_ui_state(
        move |ui, browser: &mut BrowserState| {
            let _ = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), None);
        },
        BrowserState::default(),
    );
    h.run_steps(2);
    assert!(solidcraft_ui_registry::handle_at(&format!("status:error:{key}")).is_some(), "the error mark is drawn");
    assert!(h.query_by_label(&show_issues_label("Op")).is_some(), "the action stays on a selected row");
}

/// The root cause: egui keeps a dark AND a light style and follows the
/// OS appearance. A light-mode system must not swap the table out from
/// under the painted tree - both slots carry the applied table.
#[test]
fn applied_theme_fills_both_egui_theme_slots() {
    for (name, t) in THEMES {
        let ctx = egui::Context::default();
        theme::apply_to(&ctx, &t);
        for slot in [egui::Theme::Dark, egui::Theme::Light] {
            let v = &ctx.style_of(slot).visuals;
            assert_eq!(v.panel_fill, t.ink, "{name}: {slot:?} slot's panel is the table's ink");
            // #655: SolidCraft's model - windows on the panel ground.
            assert_eq!(v.window_fill, t.ink, "{name}: {slot:?} slot's window is the table's");
            assert_eq!(v.override_text_color, Some(t.text), "{name}: {slot:?} slot's text");
            let r = contrast::ratio(t.text, v.panel_fill);
            assert!(r >= contrast::BODY, "{name}: {slot:?} slot tree label reads {r:.2}:1");
        }
        // The appearance the OS reports flips the active slot; the panel
        // the tree is drawn on stays the table's.
        for os in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(os);
            assert_eq!(ctx.global_style().visuals.panel_fill, t.ink, "{name}: OS {os:?} kept the table");
        }
    }
}
