//! The heights key card (#5231): its look as revD (theme card, caps title,
//! value column) and its placement: top-left at revD's distance, clear of the view cube and the Display pill, and
//! dropped when the pane has no room. No open operation, no rows.
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::heights_key.

use super::*;
use crate::egui_app::{viewport_hud, viewport_bar};

fn pane(w: f32, h: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))
}

#[test]
fn the_card_sits_top_left_and_clears_the_cube_and_the_pill() {
    for (w, h) in [(1366.0_f32, 768.0_f32), (900.0, 600.0), (viewport_hud::min_width(), 260.0)] {
        let p = pane(w, h);
        let cube = viewport_hud::Hud::new(p).map(|hud| hud.compass);
        let pill = viewport_bar::bar_rect(p);
        let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0)); 3];
        let card = card_rect(p, p.top() + TOP_INSET, egui::vec2(110.0, 13.0), &rows, cube, pill);
        let Some(card) = card else {
            assert!(h < 300.0, "a {w} x {h} pane has room for three rows");
            continue;
        };
        assert_eq!(card.min, egui::pos2(INSET, TOP_INSET), "top-left, at the revD distance");
        assert!(cube.is_none_or(|c| !card.intersects(c)), "the card {card:?} meets the cube");
        assert!(!card.intersects(pill), "the card {card:?} meets the Display pill");
        assert!(p.contains(card.max), "the card stays in the pane");
    }
}

#[test]
fn the_card_is_dropped_when_it_would_reach_the_pill() {
    let p = pane(260.0, 200.0);
    let pill = viewport_bar::bar_rect(p);
    let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0)); 8];
    assert_eq!(card_rect(p, p.top() + TOP_INSET, egui::vec2(110.0, 13.0), &rows, None, pill), None);
}

#[test]
fn no_open_operation_gives_no_rows() {
    let state = State::new();
    assert!(rows(&state).is_empty(), "no operation open: no key");
}

/// #5231 (a): the card takes its colours from the theme's tokens, so the
/// light theme gets a light card (revD-2) and the dark theme a dark one.
#[test]
fn the_card_follows_the_theme_tokens() {
    use crate::egui_app::theme::Tokens;
    let (dark, light) = (card_ink(&Tokens::DARK), card_ink(&Tokens::LIGHT));
    assert_eq!(light.fill, Tokens::LIGHT.ink_alt, "the light card uses the light theme's card token");
    assert_eq!(dark.fill, Tokens::DARK.ink_alt);
    assert_eq!((light.text, light.edge), (Tokens::LIGHT.text, Tokens::LIGHT.border));
    let lum = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    assert!(lum(light.fill) > 3 * 200, "the light theme's card is light: {:?}", light.fill);
    assert!(lum(dark.fill) < 3 * 100, "the dark theme's card is dark: {:?}", dark.fill);
    assert!(lum(light.text) < lum(light.fill), "the text is darker than the card on the light theme");
    assert!(lum(dark.text) > lum(dark.fill), "the text is lighter than the card on the dark theme");
}

/// #5231 (c): the card's title is in capitals, as revD.
#[test]
fn the_card_title_is_in_capitals() {
    assert_eq!(title_text("2D Contour1", None), "HEIGHTS \u{b7} 2D CONTOUR1");
}

/// #5231 (b): the values stand in one right-aligned column, whatever their
/// width.
#[test]
fn the_values_are_right_aligned_in_one_column() {
    let card = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(200.0, 80.0));
    let right = |w: f32| value_x(card, w) + w;
    assert!((right(30.0) - right(62.5)).abs() < 1e-4, "the right edges agree");
    assert!(right(30.0) < card.max.x, "the column keeps the card's padding");
}

/// #5231 (b): a wide row pushes the value column right of its name; the
/// card holds the name column, the gap and the value column.
#[test]
fn the_card_is_wide_enough_for_name_and_value() {
    let p = pane(900.0, 600.0);
    let pill = viewport_bar::bar_rect(p);
    let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0))];
    let card = card_rect(p, p.top() + TOP_INSET, egui::vec2(20.0, 13.0), &rows, None, pill).expect("room");
    assert!(card.width() >= 60.0 + 50.0 + 2.0 * PAD + SWATCH, "{card:?}");
}

/// #6367: a line with no value runs across the two columns, so it widens
/// the card only when it is wider than a name and a value together.
#[test]
fn a_line_with_no_value_runs_across_the_columns() {
    let p = pane(900.0, 600.0);
    let width = |line: f32| {
        let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0)), (egui::vec2(line, 13.0), egui::Vec2::ZERO)];
        card_rect(p, TOP_INSET, egui::vec2(20.0, 13.0), &rows, None, egui::Rect::NOTHING).expect("room").width()
    };
    assert_eq!(width(100.0), width(0.0), "a line inside the columns adds no width");
    assert_eq!(width(200.0), 2.0 * PAD + SWATCH + SWATCH_GAP + 200.0, "a longer line sets the width");
}

/// Slice 4 + 5 on #5888: the card starts at revD's 20 px under the view's
/// top edge. A folded side card is its header strip above the view, not a
/// pill on it, so nothing moves the card further down.
#[test]
fn the_card_starts_at_the_revd_inset() {
    let p = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(900.0, 600.0));
    let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0)); 2];
    let card = card_rect(p, p.top() + TOP_INSET, egui::vec2(110.0, 13.0), &rows, None, egui::Rect::NOTHING).expect("room");
    assert_eq!(card.top(), 50.0 + TOP_INSET);
    assert_eq!(card.left(), 100.0 + INSET, "at the view's left edge, inset");
}

/// #5888: a view that starts lower (under a folded card's header strip)
/// carries the card down with it: the inset is from the view's own top.
#[test]
fn the_card_follows_the_top_of_a_lower_view() {
    let rows = [(egui::vec2(60.0, 13.0), egui::vec2(50.0, 13.0)); 2];
    let at = |top: f32| {
        let p = egui::Rect::from_min_size(egui::pos2(0.0, top), egui::vec2(900.0, 600.0));
        card_rect(p, p.top() + TOP_INSET, egui::vec2(110.0, 13.0), &rows, None, egui::Rect::NOTHING).expect("room")
    };
    assert_eq!(at(84.0).top() - at(50.0).top(), 34.0, "the card moves with the view's top edge");
}

/// #8007: a radius height has no plane, and its value stays on the card: "R"
/// and the radius, the ball center named where the radius is its; the rows
/// keep the panel's order beside the heights that are still a Z.
#[test]
fn a_radius_height_keeps_its_row_with_the_radius() {
    use crate::radial_view_fixture::{Bar, open, params};
    use camcraft_app::operation::OpType;
    let bar = Bar { axis: 0, at: [0.0; 3] };
    let shown = |kind| {
        let state = open(bar, true, 1.0, params(kind));
        let rows: Vec<(String, String)> = rows(&state).into_iter().map(|r| (r.name, r.value)).collect();
        (rows, frame_name(&state))
    };
    let row = |n: &str, v: &str| (n.to_owned(), v.to_owned());
    let (rows, frame) = shown(OpType::RotaryParallel);
    let want = [row("Clearance", "R 16.20 mm"), row("Retract", "R 11.20 mm"), row("Top", "6.00 mm"), row("Bottom", "1.00 mm")];
    assert_eq!(rows, want);
    assert!(frame.is_some(), "Top and Bottom are a Z, so the title names their frame");
    for kind in [OpType::RotaryFlow, OpType::RotaryGuided] {
        let (rows, frame) = shown(kind);
        assert_eq!(rows, [row("Clearance", "R 25.00 mm (ball center)"), row("Retract", "R 20.00 mm (ball center)")], "{kind:?}");
        assert_eq!(frame, None, "{kind:?}: no row is a Z, so the title names no Z frame");
    }
}
