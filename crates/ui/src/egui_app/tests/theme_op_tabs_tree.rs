//! #2066: operation tab strip, browser tree spacing/glyph/eye reserve,
//! ribbon min-label floor and geometry highlight radius read theme tokens.
//! Provenance: our own tests over our own op tabs, browser tree and theme
//! tokens; no HSMWorks material involved.

use super::*;
use std::collections::HashMap;

use solidcraft_ui_kit::browser::BrowserState;

use crate::egui_app::browser_tree::Leaf;
use crate::egui_app::{browser_kit, browser_pane, op_page, theme, theme_files, tree_rows};
use crate::state::HoverHit;
use camcraft_app::commands::CreateOperation;
use camcraft_app::operation::SrcRef;

const CUSTOM_THEME_JSON: &str = r##"{
  "format": "camcraft-theme/1",
  "descriptor": { "name": "Issue2066 Custom" },
  "base": "dark",
  "colors": { "accent": "#2A7F79", "accent_hover": "#3CA099", "selection_stroke": "#11AA55" },
  "geometry": {
    "radius_widget": 9, "font_label": 16.0, "font_label_min": 14.0,
    "font_row": 14.0, "font_row_suffix": 11.0, "row_height": 28.0, "cell_h": 34.0,
    "tree_glyph_px": 22.0, "tree_inset_x": 18.0, "tree_indent": 26.0, "tree_eye_reserve": 36.0,
    "tree_pad_x": 10.0, "tree_pad_y": 5.0, "tree_suffix_gap": 11.0, "tree_header_boost": 3.0,
    "highlight_stroke_px": 5.0
  }
}"##;

fn collect_shapes<S>(h: &Harness<'_, S>) -> Vec<egui::Shape> {
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

fn image_rect(shape: &egui::Shape) -> Option<egui::Rect> {
    match shape {
        egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => Some(m.calc_bounds()),
        egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default() => Some(r.rect),
        _ => None,
    }
}

fn parse_custom() -> theme::Tokens {
    theme_files::parse_text(CUSTOM_THEME_JSON, "custom-2066")
        .expect("custom #2066 theme tokens must parse")
        .tokens
}

fn near(a: f32, b: f32, msg: &str) {
    assert!((a - b).abs() < 0.15, "{msg}: got {a}, expected {b}");
}

fn measure_geo_outline(pal: theme::Tokens) -> egui::epaint::RectShape {
    let mut seeded = ShellUi::seeded();
    let face = seeded.state.geo_chips()[0].sel.clone();
    seeded.state.hover = Some(HoverHit {
        entity: face.entity,
        facet: 0,
        feature: Some(face.feature),
    });
    let mut h = Harness::builder()
        .with_size(Vec2::new(600.0, 500.0))
        .build_ui_state(
            move |ui, st: &mut State| {
                theme::apply_to(ui.ctx(), &pal);
                op_page::operation_page(ui, st, "Contour1", &pal);
            },
            seeded.state,
        );
    h.run_steps(2);
    collect_shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            egui::Shape::Rect(r) if r.stroke.color == pal.selection_stroke && r.fill == egui::Color32::TRANSPARENT => Some(r),
            _ => None,
        })
        .expect("hovered geometry row paints selection stroke outline")
}

#[test]
fn geo_row_highlight_reads_widget_radius_and_stroke() {
    // Mutate only the already-existing `radius_widget` and `selection_stroke`.
    let mut pal = theme::Tokens::DARK;
    pal.radius_widget = 9;
    pal.selection_stroke = egui::Color32::from_rgb(0x11, 0xAA, 0x55);
    let outline = measure_geo_outline(pal);
    assert_eq!(outline.corner_radius, egui::CornerRadius::same(9), "highlight radius must come from pal.radius_widget");
    near(outline.stroke.width, 2.0, "default highlight stroke width");

    // Custom highlight_stroke_px must resize the stroke.
    let outline2 = measure_geo_outline(parse_custom());
    assert_eq!(outline2.corner_radius, egui::CornerRadius::same(9));
    near(outline2.stroke.width, 5.0, "custom highlight stroke width");
}

#[test]
fn browser_tree_and_pane_follow_theme_tokens() {
    // #5952: the rows are the kit Browser's. Its geometry is the kit's
    // (one indent per depth), the row glyph CamCraft paints sits in the
    // kit's 16-point icon slot, and the pane's own strip keeps our tokens.
    let make_row = |label: &str, suffix: &str, kind, icon, depth| tree_rows::Row {
        label: label.into(),
        suffix: suffix.into(),
        kind,
        icon,
        state: None, live: None, mark: None,
        selected: false,
        hidden: false,
        depth,
    };
    let make_rows = || {
        vec![
            make_row("Setups", "", tree_rows::Kind::Section, Some(Icon::Setup), 0),
            make_row("Setup1", "", tree_rows::Kind::Setup(true), None, 1),
            make_row("LongContourOperationName", "ok", tree_rows::Kind::Op, Some(Icon::Toolpaths), 2),
        ]
    };
    let leaves = || vec![Leaf::Setups, Leaf::Setup("Setup1".into()), Leaf::Op("LongContourOperationName".into())];
    let run_tree = |with_icons: bool| -> Vec<egui::Shape> {
        let (rows, leaves) = (make_rows(), leaves());
        let mut h = Harness::builder().with_size(Vec2::new(300.0, 240.0)).build_ui_state(
            move |ui, browser: &mut BrowserState| {
                let icons = with_icons.then(|| IconSet::load(ui.ctx()));
                let _ = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), icons.as_ref());
            },
            BrowserState::default(),
        );
        h.run_steps(2);
        collect_shapes(&h)
    };
    let find_txt = |shapes: &[egui::Shape], prefix: &str| {
        shapes
            .iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing tree text {prefix:?}"))
    };
    let tree = run_tree(false);
    let (sec, op) = (find_txt(&tree, "Setups"), find_txt(&tree, "LongContour"));
    assert!(op.pos.x > sec.pos.x, "a deeper row starts further right");
    let suffix = find_txt(&tree, "ok");
    assert!(suffix.pos.x > op.pos.x, "the suffix is drawn after the name");
    let tex = run_tree(true);
    let img = tex
        .iter()
        .find_map(|s| image_rect(s).filter(|r| r.width() > 9.5))
        .unwrap_or_else(|| panic!("textured tree icon"));
    near(img.width(), 16.0, "the row glyph fills the kit's icon slot");
    let custom = parse_custom();

    // 3. browser_pane header margin + drag insertion line stroke
    let mut seeded = ShellUi::seeded();
    let entity = model::find_by_name(&seeded.state.world, "Contour1").expect("Contour1");
    let op = model::operation_of(&seeded.state.world, &entity).expect("op").clone();
    seeded.state.history.execute(
        &seeded.state.world,
        CreateOperation::new(&seeded.state.world, "Contour2", &op.tool, SrcRef::Stock, op.params)
            .expect("second op"),
    );
    let mut bh = Harness::builder()
        .with_size(Vec2::new(320.0, 500.0))
        .build_ui_state(
            move |ui, st: &mut State| {
                browser_pane::browser(ui, st, &custom, None);
            },
            seeded.state,
        );
    bh.run_steps(3);
    use egui_kittest::kittest::Queryable;
    let view_btn = bh.get_by_label("View").rect();
    let b_shapes = collect_shapes(&bh);
    let strip = b_shapes
        .iter()
        .find_map(|s| match s {
            egui::Shape::Rect(r) if r.fill == custom.strip_fill() && r.rect.intersects(view_btn) => Some(r.rect),
            _ => None,
        })
        .expect("browser strip background");
    near(view_btn.left() - strip.left(), 10.0, "custom browser bar pad x");
    near(view_btn.top() - strip.top(), 5.0, "custom browser bar pad y");

    // Drag Contour1 onto Contour2 and hold over Contour2 so the insertion rule stays painted.
    let find_row_y = |prefix: &str| {
        b_shapes
            .iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => Some(t.pos.y + 4.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("painted row {prefix:?}"))
    };
    let from = egui::pos2(80.0, find_row_y("Contour1"));
    // The top of the target row: the kit marks a drop before it there.
    let to = egui::pos2(80.0, find_row_y("Contour2") - 4.0);
    bh.input_mut().events.push(egui::Event::PointerMoved(from));
    bh.run_steps(3);
    bh.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    bh.run_steps(3);
    bh.input_mut().events.push(egui::Event::PointerMoved(to));
    bh.run_steps(3);
    let drag_line = collect_shapes(&bh)
        .into_iter()
        .find_map(|s| match s {
            egui::Shape::LineSegment { stroke, .. } if (stroke.width - 2.0).abs() < 0.01 => Some(stroke.width),
            _ => None,
        })
        .expect("the kit's drop rule is painted");
    near(drag_line, 2.0, "the kit's drop rule");
}
