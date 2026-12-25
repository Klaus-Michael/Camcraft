//! #1120 review of #4073: the kept holder outline follows a theme change
//! of its inks, and the same inputs build nothing. Since #4338 the test
//! runs `holder_drawing::outline` in an egui frame (the old `drawing()`
//! entry is gone) and reads the painted shapes and `builds()`.
//! Provenance: our own tests over the built-in holder library.

use egui::{Color32, Pos2, Rect, Shape};

use super::*;
use crate::egui_app::theme::{self, Tokens};

/// One egui frame that draws the holder `row`; returns the stroke and
/// fill colours of the painted shapes.
fn frame(ctx: &egui::Context, e: &HolderEntry) -> Vec<Color32> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_max(Pos2::ZERO, Pos2::new(800.0, 600.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        super::super::holder_drawing::outline(ui, e, clamps(e), Vec2::new(400.0, 300.0), Unit::Millimeters, true);
    });
    out.textures_delta.clear();
    let mut inks = Vec::new();
    for clipped in &out.shapes {
        collect(&clipped.shape, &mut inks);
    }
    inks
}

fn collect(s: &Shape, inks: &mut Vec<Color32>) {
    match s {
        Shape::Vec(v) => v.iter().for_each(|s| collect(s, inks)),
        Shape::LineSegment { stroke, .. } => inks.push(stroke.color),
        Shape::Path(p) => {
            inks.push(p.fill);
            if let egui::epaint::ColorMode::Solid(c) = p.stroke.color {
                inks.push(c);
            }
        }
        _ => {}
    }
}

#[test]
fn a_theme_change_of_the_inks_builds_the_holder_outline_again() {
    let rows = holders::rows();
    let Some(row) = rows.iter().find(|r| r.entry.points(0.0, r.entry.gauge_len).is_ok()) else {
        panic!("the library has a holder with an outline");
    };
    let ctx = egui::Context::default();
    theme::set_current(&Tokens::DARK);
    let old = frame(&ctx, &row.entry);
    assert!(old.contains(&Tokens::DARK.tool_body) && old.contains(&Tokens::DARK.tool_dim), "the theme's inks: {old:?}");
    let b = builds();
    let _ = frame(&ctx, &row.entry);
    assert_eq!(builds(), b, "the same inputs build nothing");

    let mut t = Tokens::DARK;
    t.tool_axis = Color32::from_rgb(1, 2, 3);
    t.tool_body = Color32::from_rgb(4, 5, 6);
    t.tool_edge = Color32::from_rgb(7, 8, 9);
    t.tool_dim = Color32::from_rgb(10, 11, 12);
    theme::set_current(&t);
    let next = frame(&ctx, &row.entry);
    assert_eq!(builds(), b + 1, "new inks build the outline once");
    for (what, c) in [("axis", t.tool_axis), ("body", t.tool_body), ("edge", t.tool_edge), ("dimension", t.tool_dim)] {
        assert!(next.contains(&c), "the {what} line has the new ink: {next:?}");
    }
    assert!(!next.contains(&Tokens::DARK.tool_body), "no old body ink stays: {next:?}");
    let _ = frame(&ctx, &row.entry);
    assert_eq!(builds(), b + 1, "and then holds");
    theme::set_current(&Tokens::DARK);
}
