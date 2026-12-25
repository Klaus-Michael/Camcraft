//! #2021: each theme supplies the ribbon's row heights, gaps and glyph ink.
//! Structural checks only: tokens of each shipped theme file and the painted
//! text positions. The tab text and the caption text fit in their rows, the
//! rows stack without overlap, and the glyph ink reads on the ribbon ground.
//! Provenance: our own tests over our own ribbon and theme files.

use super::structural::painted;
use super::*;
use crate::egui_app::{contrast, theme_files};
use crate::egui_app::theme::{Tokens, ribbon_h};

/// Text height of one line: the egui line box is about 1.2 to 1.3 times
/// the font size, so 1.3 is the estimate here.
pub(super) fn line_h(px: f32) -> f32 {
    px * 1.3
}

fn theme_tokens(file: &str) -> Tokens {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes").join(file);
    match theme_files::load(&path) {
        Ok(t) => t.tokens,
        Err(why) => panic!("shipped theme {file} must load: {why}"),
    }
}

pub(super) fn each_theme() -> [(&'static str, Tokens); 2] {
    [("horizon-day", theme_tokens("horizon-day.json")), ("teal-night", theme_tokens("teal-night.json"))]
}

#[test]
fn tab_text_and_caption_text_fit_their_rows_in_each_theme() {
    for (name, t) in each_theme() {
        // One line of the folded row with 4 px clear above and below.
        assert!(t.ribbon_tab_h >= line_h(t.font_label) + 8.0, "{name}: the folded row does not fit its text");
        // One caption line with 2 px clear above and below.
        assert!(t.ribbon_caption_row_h >= line_h(t.font_caption) + 4.0, "{name}: caption text does not fit its row");
        // The caption row starts clear of the button label under the glyph.
        let label_bottom = t.glyph_px + 2.0 + line_h(t.font_label);
        assert!(t.cell_h + t.ribbon_caption_gap >= label_bottom + 2.0, "{name}: caption touches the button label");
        // The rows stack inside the open ribbon: the sum is its height.
        let rows_end = t.ribbon_cell_top_gap + t.cell_h + t.ribbon_caption_gap + t.ribbon_caption_row_h;
        assert!((ribbon_h(&t) - (rows_end + t.ribbon_bottom_gap)).abs() < f32::EPSILON, "{name}: stray ribbon space");
    }
}

#[test]
fn ribbon_ink_reads_on_the_ribbon_ground_in_each_theme() {
    for (name, t) in each_theme() {
        let r = contrast::ratio(t.ribbon_ink, t.strip_fill());
        assert!(r >= 4.5, "{name}: ribbon ink reads {r:.1}:1 on the ribbon ground");
    }
    for (name, t) in [("DARK", Tokens::DARK), ("LIGHT", Tokens::LIGHT)] {
        let r = contrast::ratio(t.ribbon_ink, t.strip_fill());
        assert!(r >= 4.5, "{name}: ribbon ink reads {r:.1}:1");
    }
    assert_eq!(theme_tokens("teal-night.json").ribbon_ink, egui::Color32::WHITE, "dark theme: white glyphs");
}

#[test]
fn a_theme_with_unreadable_ribbon_ink_is_refused() {
    let text = r##"{"format":"camcraft-theme/1","descriptor":{"name":"x"},"base":"dark","colors":{"ribbon_ink":"#2C3037"}}"##;
    let why = theme_files::parse_text(text, "t.json").err().unwrap_or_default();
    assert!(why.contains("ribbon_ink"), "refusal names the token: {why}");
}

#[test]
fn ribbon_text_rows_stack_top_to_bottom() {
    let mut h = Harness::builder().with_size(Vec2::new(1920.0, 1080.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let texts = painted(&h);
    // The group labels paint after the application bar's menus of the same names.
    let find = |want: &str| texts.iter().rev().find(|(t, _)| t == want).map(|(_, p)| *p);
    let face = find("Face").expect("the Face button paints its label");
    let caption = find("2D").expect("the 2D group label paints");
    let pal = theme::current();
    assert!(caption.y - face.y >= line_h(pal.font_label) + 2.0, "caption touches the button label");
}


mod issue_2064_pins {
    use std::path::PathBuf;
    use camcraft_app::commands::theme_set;
    use camcraft_app::schema::ThemeRef;

    struct TempTheme(PathBuf);

    impl TempTheme {
        fn write(tag: &str, geom: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "camcraft_issue2064_{}_{}_{}.json",
                std::process::id(),
                tag,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos())
            ));
            let json = format!(
                r#"{{
  "format": "camcraft-theme/1",
  "descriptor": {{
    "name": "Pin {tag}",
    "creator": "test",
    "description": "issue 2064 pin"
  }},
  "base": "dark",
  "geometry": {{ {geom} }}
}}"#
            );
            std::fs::write(&path, json).expect("write temp theme");
            Self(path)
        }
    }

    impl Drop for TempTheme {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn apply_geom(h: &mut crate::egui_app::test_harness::Harness<'static, super::super::ShellUi>, tag: &str, geom: &str) -> TempTheme {
        let f = TempTheme::write(tag, geom);
        let p = f.0.to_string_lossy().into_owned();
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::File(p));
        h.run_steps(3);
        f
    }

    fn find_text_x(h: &crate::egui_app::test_harness::Harness<'static, super::super::ShellUi>, needle: &str) -> f32 {
        super::super::structural::painted(h)
            .into_iter()
            .find(|(text, _)| text == needle)
            .unwrap_or_else(|| panic!("missing painted text {needle:?}"))
            .1
            .x
    }

    fn walk_status_rects(
        shape: &egui::Shape,
        center_y: f32,
        width: f32,
        strip_fill: egui::Color32,
        out: &mut Vec<(f32, f32)>,
    ) {
        match shape {
            egui::Shape::Rect(r)
                if r.fill == strip_fill
                    && r.rect.top() > center_y
                    && r.rect.width() >= width * 0.5
                    && r.rect.height() >= 8.0
                    && r.rect.height() <= 120.0 =>
            {
                out.push((r.rect.top(), r.rect.height()));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    walk_status_rects(s, center_y, width, strip_fill, out);
                }
            }
            _ => {}
        }
    }

    fn bottom_strip_height(h: &crate::egui_app::test_harness::Harness<'static, super::super::ShellUi>) -> f32 {
        let cr = h.ctx.content_rect();
        // #5233: the status strip is on the panel ground (`ink`), as in revD.
        let strip_fill: egui::Color32 = super::super::theme::current().ink;
        let mut heights = Vec::new();
        for c in &h.output().shapes {
            walk_status_rects(&c.shape, cr.center().y, cr.width(), strip_fill, &mut heights);
        }
        heights.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, h)| h).expect("status strip background rect must paint")
    }

    #[test]
    fn status_strip_height_tracks_theme_controls_and_status_h() {
        let _g = super::super::snapshot_guard();
        let mut h = super::super::shell_harness();
        h.run_steps(3);
        let base_strip = bottom_strip_height(&h);

        let _t1 = apply_geom(&mut h, "status_controls", r#""control_height": 34.0"#);
        let control_strip = bottom_strip_height(&h);
        assert!(
            control_strip >= base_strip + 12.0,
            "increasing control_height to 34 must grow the status bar (strip stayed {control_strip} vs {base_strip})"
        );

        let _t2 = apply_geom(&mut h, "status_font", r#""font_row": 26.0"#);
        let font_strip = bottom_strip_height(&h);
        assert!(
            font_strip >= base_strip + 10.0,
            "increasing font_row to 26 must grow the status bar (strip stayed {font_strip} vs {base_strip})"
        );

        let _t3 = apply_geom(&mut h, "status_h_direct", r#""status_h": 42.0"#);
        let explicit_strip = bottom_strip_height(&h);
        assert!(
            (explicit_strip - base_strip - 18.0).abs() <= 1.5,
            "status_h=42 should grow status bar by 18px from 24 (delta = {})",
            explicit_strip - base_strip
        );

        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
        h.run_steps(2);
    }

    #[test]
    fn the_machine_type_button_follows_theme_pad_and_gap() {
        // The machine type button stands left of the Setup group. Its
        // padding is `ribbon_tab_pad_x` (half on each side of its text, half
        // again after its mark), and `ribbon_tab_gap` stands between the
        // button and the group.
        let _g = super::super::snapshot_guard();
        let mut h = super::super::shell_harness();
        h.state_mut().state.session_prefs.library.show_machine_type = true; // 43c: the button is a preference
        h.run_steps(3);
        let base_mode = find_text_x(&h, "Milling");
        let base_setup = find_text_x(&h, "Setup");
        let _t2 = apply_geom(&mut h, "tab_metrics", r#""ribbon_tab_pad_x": 22.0, "ribbon_tab_gap": 10.0"#);
        let pad_mode = find_text_x(&h, "Milling");
        let pad_setup = find_text_x(&h, "Setup");
        let dt = crate::egui_app::theme::Tokens::DARK;
        let want_mode = (22.0 - dt.ribbon_tab_pad_x) * 0.5;
        assert!(
            (pad_mode - base_mode - want_mode).abs() <= 1.5,
            "ribbon_tab_pad_x 22 must shift the mode text right by {want_mode}px (got {})",
            pad_mode - base_mode
        );
        let want_setup = (22.0 - dt.ribbon_tab_pad_x) * 1.5 + (10.0 - dt.ribbon_tab_gap);
        assert!(
            (pad_setup - base_setup - want_setup).abs() <= 1.5,
            "pad_x and gap must shift the Setup group right by {want_setup}px (got {})",
            pad_setup - base_setup
        );
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
        h.run_steps(2);
    }
}
#[test]
fn builtin_caption_font_fits_caption_row() {
    for (name, t) in [("DARK", Tokens::DARK), ("LIGHT", Tokens::LIGHT)] {
        assert!(
            t.ribbon_caption_row_h >= line_h(t.font_caption) + 4.0,
            "{name}: font_caption {} px exceeds ribbon_caption_row_h {} px",
            t.font_caption,
            t.ribbon_caption_row_h
        );
    }
}
