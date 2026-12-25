//! #2065: shared dropdown menu widths, recent width, trigger gap, and
//! row horizontal padding come from the theme and clamp inside narrow windows.
//! Provenance: our own structural tests over our own dropdown drawers.

use camcraft_app::machine::Kind as MachineKind;
use camcraft_app::operation::Section;
use egui::{CornerRadius, Pos2, Rect, Stroke, TextureId, Vec2};

use super::*;

#[test]
fn hostile_direct_dropdown_tokens_and_tiny_windows_stay_usable() {
    let mut pal = theme::Tokens::DARK;
    pal.menu_width = f32::NAN;
    pal.menu_gap = f32::NEG_INFINITY;
    pal.menu_pad_x = -900.0;
    pal.row_height = f32::NAN;
    let g = pal.dropdown();
    assert!(g.menu_width.is_finite() && g.menu_width > 0.0);
    assert!(g.gap.is_finite() && g.gap >= 0.0);
    assert!(g.pad_x.is_finite() && g.pad_x >= 0.0);
    assert!(g.icon_text_x.is_finite() && g.box_px.is_finite());
    for available in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(g.fit_width(g.menu_width, available), g.menu_width);
    }
    assert_eq!(g.fit_width(g.menu_width, -20.0), 0.0);
    for width in [0.0, 20.0, 39.0] {
        let bounds = Rect::from_min_size(Pos2::new(300.0, 0.0), Vec2::new(width, 200.0));
        let fitted = g.fit_width(g.menu_width, width);
        let left = g.fit_left(600.0, bounds, fitted);
        assert_eq!(fitted, width, "the popup fits even below normal minimum widths");
        assert!(left >= bounds.left() && left + fitted <= bounds.right());
        assert_eq!(g.fit_left(100.0, bounds, fitted), bounds.left());
    }
    for row_height in [0.0, 1000.0] {
        let pal = theme::Tokens { row_height, ..theme::Tokens::DARK };
        let g = pal.dropdown();
        assert!((6.0..=16.0).contains(&g.box_px));
        assert!(g.icon_text_x <= g.pad_x * 1.5 + 24.0);
    }
}

struct RestoreDark;

impl Drop for RestoreDark {
    fn drop(&mut self) {
        theme::set_current(&theme::Tokens::DARK);
    }
}

struct Drawn {
    rects: Vec<egui::epaint::RectShape>,
    texts: Vec<(String, Pos2, Rect)>,
}

fn collect_drawn(h: &Harness<'static, ShellUi>) -> Drawn {
    fn walk(shape: &egui::Shape, clip: Rect, out: &mut Drawn) {
        match shape {
            egui::Shape::Rect(r) if r.fill_texture_id() == TextureId::default() => {
                out.rects.push(r.clone());
            }
            egui::Shape::Text(t) => out.texts.push((t.galley.text().to_owned(), t.pos, clip)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Drawn { rects: Vec::new(), texts: Vec::new() };
    for s in &h.output().shapes {
        walk(&s.shape, s.clip_rect, &mut out);
    }
    out
}

fn popup_panel(drawn: &Drawn, pal: &theme::Tokens, contains_text: &str) -> Rect {
    let menu_rad = CornerRadius::same(pal.radius_menu);
    drawn
        .rects
        .iter()
        .filter(|r| {
            r.fill == pal.ink
                && r.stroke == Stroke::NONE
                && r.corner_radius == menu_rad
                && r.rect.width() < 700.0
                && drawn
                    .texts
                    .iter()
                    .any(|(t, p, _)| t.contains(contains_text) && r.rect.contains(*p))
        })
        .map(|r| r.rect)
        .min_by(|a, b| a.width().total_cmp(&b.width()))
        .unwrap_or_else(|| {
            let matching_texts: Vec<_> = drawn
                .texts
                .iter()
                .filter(|(t, _, _)| t.contains(contains_text))
                .map(|(t, p, _)| (t.as_str(), *p))
                .collect();
            panic!(
                "expected popup panel containing {contains_text:?}; matching_texts={matching_texts:?}; radius={:?}",
                drawn.rects.iter().filter(|r| r.fill == pal.ink && r.rect.width() < 700.0).map(|r| (r.rect, r.corner_radius, r.stroke)).collect::<Vec<_>>()
            );
        })
}

fn text_entry(drawn: &Drawn, exact_or_prefix: &str, panel: Rect) -> (Pos2, Rect) {
    drawn
        .texts
        .iter()
        .find(|(t, p, _)| t.starts_with(exact_or_prefix) && panel.contains(*p))
        .map(|(_, p, c)| (*p, *c))
        .unwrap_or_else(|| panic!("expected row text {exact_or_prefix:?} inside {panel:?}"))
}

fn custom_theme_file(tag: &str, body: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft_drop_theme_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test theme dir");
    let path = dir.join("custom.json");
    std::fs::write(&path, body).expect("write test theme file");
    path
}

#[test]
fn narrow_window_clamps_dropdown_widths_to_stay_on_screen() {
    let _g = snapshot_guard();
    let pal = theme::Tokens::DARK;
    let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(160.0, super::super::shell::RIBBON_H));
    let near_right = Rect::from_min_size(Pos2::new(100.0, 24.0), Vec2::new(50.0, 30.0));

    // #5889: a group menu (here the 2D family's) under a label, or under a
    // More button, near the right edge.
    let kinds = crate::ribbon_tabs::kinds_of(Section::Mill2D, MachineKind::Mill, &[]);
    let group = panes::GroupDrawn {
        title: "2D",
        key: panes::MenuKey::Section(Section::Mill2D),
        cmds: kinds.into_iter().map(Cmd::Create).collect(),
        rect: Some(near_right),
        label: Some(near_right),
        more: Some(near_right),
        rest: vec![Cmd::Create(0)],
        shown: 0,
    };
    for at_more in [false, true] {
        let d = panes::drop_of(&group, narrow, &pal, at_more).expect("a drawn group has a menu");
        assert!(!d.rows.is_empty(), "the group menu has rows");
        for (_, r) in d.rows {
            assert!(r.width() <= narrow.width() && r.right() <= narrow.right(), "group menu row overflowed {narrow:?}: {r:?}");
        }
    }

    // #5959: the menus of the application bar are the kit's menu popup; the
    // kit sizes and places them (the screen clamp is the kit's own).

    // #5952: the Browser row menus are the kit's menu popup; the kit places
    // them inside the screen (its own tests), so no panel is measured here.
}

#[test]
fn all_dropdown_drawers_follow_theme_tokens() {
    let _g = snapshot_guard();
    let _restore = RestoreDark;
    let json = r#"{
        "format": "camcraft-theme/1",
        "descriptor": { "name": "Wide Drops" },
        "base": "dark",
        "geometry": {
            "menu_width": 260.0,
            "menu_gap": 10.0,
            "menu_pad_x": 16.0
        }
    }"#;
    let parsed = super::super::theme_files::parse_text(json, "wide.json")
        .expect("dropdown theme tokens must parse");
    let custom_pal = parsed.tokens;
    let path = custom_theme_file("all_drawers", json);

    // A 900-point window, so that the 2D family is trimmed.
    const NARROW: f32 = 900.0;
    let mut h = Harness::builder().with_size(Vec2::new(NARROW, 720.0)).build_ui_state(frame, ShellUi::seeded());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::File(path.to_string_lossy().into_owned()));
    h.run_steps(2);
    let pal = theme::current();
    assert_eq!(pal, custom_pal, "custom dropdown theme is active");

    // The group menu (the 2D family's). The other lists are the kit's.
    h.state_mut().state.ribbon_more = Some(Section::Mill2D);
    h.run_steps(2);
    let rows = super::ribbon_kit_row::drop_rows(&h);
    let label = super::ribbon_kit_row::drawn(&h)
        .group_of(panes::MenuKey::Section(Section::Mill2D))
        .and_then(|g| g.label)
        .expect("the 2D group's label is drawn");
    assert!((rows[0].1.width() - 260.0).abs() < 0.01);
    assert!((rows[0].1.top() - label.bottom() - 10.0).abs() < 0.01);
    let first_sec_label = match rows[0].0 {
        Cmd::Create(i) => panes::TYPES[i],
        _ => "",
    };
    let drawn = collect_drawn(&h);
    let panel = popup_panel(&drawn, &pal, first_sec_label);
    assert!((panel.width() - 260.0).abs() < 0.01, "section panel: {panel:?}");
    assert!(
        (panel.top() - label.bottom() - 10.0).abs() < 0.01,
        "section top {} vs label bottom {} + 10",
        panel.top(),
        label.bottom(),
    );
    // The shell harness loads the icon set, so the operation row wears
    // its kind icon: the label clears it by the padding (8 + 16 + 16).
    let (txt_pos, _) = text_entry(&drawn, first_sec_label, panel);
    assert!((txt_pos.x - (panel.left() + 40.0)).abs() < 0.5, "section text x: {txt_pos:?} vs panel {panel:?}");
    h.state_mut().state.ribbon_more = None;

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
