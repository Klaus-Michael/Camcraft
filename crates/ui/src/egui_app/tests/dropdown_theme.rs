//! #2065: shared dropdown menu widths, recent width, trigger gap, and
//! row horizontal padding come from the theme and clamp inside narrow windows.
//! Provenance: our own structural tests over our own dropdown drawers.

use camcraft_app::machine::Kind as MachineKind;
use camcraft_app::operation::Section;
use camcraft_app::recent::RecentKind;
use egui::{CornerRadius, Pos2, Rect, Stroke, TextureId, Vec2};
use egui_kittest::kittest::Queryable;

use super::super::recent_drop;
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

    let view_rows = panes::view_rows_of(near_right, narrow, &pal, false);
    assert!(view_rows.iter().all(|(_, r)| r.width() <= narrow.width() && r.right() <= narrow.right()));
    assert!(view_rows[0].1.width() >= 80.0);

    // #5957: the Theme door is the kit's menu popup; the kit sizes and
    // places it (the screen clamp is the kit's own).

    // #5889: a group menu (here the 2D Create group's) under a label near
    // the right edge.
    let plan = panes::tab_plan(crate::ribbon_tabs::WorkTab::Ops(Section::Mill2D), MachineKind::Mill, &[]);
    let group = panes::GroupDrawn {
        title: panes::CREATE,
        key: panes::MenuKey::Section(Section::Mill2D),
        cmds: plan[0].cells.clone(),
        rect: Some(near_right),
        label: Some(near_right),
        shown: 0,
    };
    let d = panes::drop_of(&group, narrow, &pal).expect("a drawn group has a menu");
    assert!(!d.rows.is_empty(), "the group menu has rows");
    for (_, r) in d.rows {
        assert!(r.width() <= narrow.width() && r.right() <= narrow.right(), "group menu row overflowed {narrow:?}: {r:?}");
    }

    // #5959: the recent list is the kit's menu popup; the kit sizes and
    // places it (the screen clamp is the kit's own).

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

    // #5500: a 900-point window, so that the 2D tab is trimmed.
    const NARROW: f32 = 900.0;
    let mut h = Harness::builder().with_size(Vec2::new(NARROW, 720.0)).build_ui_state(frame, ShellUi::seeded());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::File(path.to_string_lossy().into_owned()));
    h.run_steps(2);
    let pal = theme::current();
    assert_eq!(pal, custom_pal, "custom dropdown theme is active");

    // `Harness::build_ui_state` wraps the frame in an 8 px CentralPanel
    // margin, and the menu bar (#4484) stands over the ribbon card.
    let top = 8.0 + panes::menu_bar_h(&pal);
    let panel = Rect::from_min_size(Pos2::new(8.0, top), Vec2::new(NARROW - 16.0, panes::ribbon_panel_h(&pal, 720.0)));
    let strip = panes::card_rect(panel);
    // #5889: the buttons and the group menu rows are the ones the frame drew.
    use crate::ribbon_tabs::WorkTab;
    panes::select_tab(&mut h.state_mut().state, WorkTab::Setup);
    h.run_steps(2);
    // A door's list anchors under the card (its button down to the row's bottom).
    let cells = super::ribbon_kit_row::drawn(&h).anchors;
    let btn = |cmd: Cmd| cells.iter().find(|c| c.cmd == cmd).expect("ribbon button").rect;

    // 1. the group menu (the 2D tab's Create group)
    h.state_mut().state.ribbon_more = Some(Section::Mill2D);
    h.run_steps(2);
    let rows = super::ribbon_kit_row::drop_rows(&h);
    let label = super::ribbon_kit_row::drawn(&h)
        .group_of(panes::MenuKey::Section(Section::Mill2D))
        .and_then(|g| g.label)
        .expect("the Create group's label is drawn");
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

    // 2. layout::view_rows / view_drop (width, gap, checkbox inset, text inset, expand hit zone)
    let view_btn = btn(Cmd::View);
    let vrows = panes::view_rows_of(view_btn, strip, &pal, false);
    assert!((vrows[0].1.width() - 260.0).abs() < 0.01);
    assert!((vrows[0].1.top() - view_btn.bottom() - 10.0).abs() < 0.01);
    h.state_mut().state.ribbon_view_open = true;
    h.run_steps(2);
    let drawn = collect_drawn(&h);
    let panel = popup_panel(&drawn, &pal, "Viewport");
    assert!((panel.width() - 260.0).abs() < 0.01);
    assert!((panel.top() - view_btn.bottom() - 10.0).abs() < 0.01);
    let (txt_pos, _) = text_entry(&drawn, "Viewport", panel);
    assert!((txt_pos.x - (panel.left() + 40.0)).abs() < 0.5, "view text x: {txt_pos:?}");
    let vp_row = vrows[0].1;
    let cbox = drawn
        .rects
        .iter()
        .find(|r| r.fill == pal.accent && vp_row.contains(r.rect.center()))
        .expect("Viewport checkbox fill drawn")
        .rect;
    assert!((cbox.center().x - (panel.left() + 20.0)).abs() < 0.5, "checkbox center x: {cbox:?}");
    // Pressing inside the 10px menu_gap (8px below button bottom) must NOT close the View door.
    let gap_click = Pos2::new(view_btn.center().x, view_btn.bottom() + 8.0);
    set_pos(&mut h, gap_click);
    button_at(&mut h, egui::PointerButton::Primary, gap_click, true);
    button_at(&mut h, egui::PointerButton::Primary, gap_click, false);
    assert!(h.state().state.ribbon_view_open, "button.expand(gap) keeps View door open in 10px gap");
    h.state_mut().state.ribbon_view_open = false;

    // 3. The Theme door is the kit's menu popup (#5957): it sizes and places itself.

    // 4. recent_drop
    let dummy = path.with_file_name("sample.camproj");
    std::fs::write(&dummy, b"{}").ok();
    h.state_mut().state.recent.add(RecentKind::Project, &dummy);
    let open_btn = btn(Cmd::Project);
    h.state_mut().state.ribbon_recent_open = Some(RecentKind::Project);
    h.run_steps(2);
    // #5959: the list is the kit's menu popup, sized by the kit (the
    // `recent_width` token no longer applies); it opens under the button.
    let clear = h.get_by_label(recent_drop::CLEAR).rect();
    assert!(clear.top() >= open_btn.bottom(), "the recent list opens under Open: {clear:?} vs {open_btn:?}");
    h.state_mut().state.ribbon_recent_open = None;

    // #5952: the tree and fixture menus are the kit's menu popup, sized and
    // placed by the kit; the dropdown tokens no longer apply to them.

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
