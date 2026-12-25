//! #7534: the layout maths of the zone below the 3D view and of the view's
//! least size: the card lies under the view's room and spans it between the
//! side columns, its height clamps so the view keeps its least height, and
//! a tiny or broken room gives no panic and no NaN.
//! Gate map: covers ui::egui_app::workspace::below_view and view_min.
//! Provenance: our own tests over our own code.

use egui::{pos2, vec2, Rect};
use solidcraft_panel_layout::{PanelKind, Zone};

use super::{on_band, zone_rect, SNAP};
use crate::egui_app::shell::Tab;
use crate::egui_app::workspace::cards::CARD_GAP;
use crate::egui_app::workspace::engine::{self, BOTTOM_MAX_WIDTH, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH};
use crate::egui_app::workspace::view_min::{shrink, VIEW_MIN_HEIGHT};

/// The room between a 229-point Browser and a 296-point Properties column
/// in a 1366 x 768 window, under the ribbon.
fn room() -> Rect {
    Rect::from_min_max(pos2(243.0, 120.0), pos2(1056.0, 740.0))
}

#[test]
fn the_card_lies_under_the_view_between_the_side_columns() {
    let r = room();
    let card = zone_rect(r, 200.0).expect("a card rect");
    assert_eq!(card.left(), r.left(), "it starts at the left column's edge");
    assert_eq!(card.right(), r.right(), "it ends at the right column's edge");
    assert_eq!(card.bottom(), r.bottom(), "it stands on the room's lower edge, so it never covers the status strip");
    assert_eq!(card.height(), 200.0);
    let view_bottom = card.top() - CARD_GAP;
    assert!(view_bottom - r.top() >= VIEW_MIN_HEIGHT, "the view keeps its least height above it");
}

#[test]
fn the_height_clamps_so_the_view_keeps_its_least_height() {
    let r = room();
    let tall = zone_rect(r, 5_000.0).expect("a card rect");
    assert!((tall.top() - CARD_GAP - r.top() - VIEW_MIN_HEIGHT).abs() < 0.01, "the view keeps exactly its least height: {tall:?}");
    let low = zone_rect(r, 10.0).expect("a card rect");
    assert_eq!(low.height(), MIN_HEIGHT, "never lower than a panel's least height");
}

#[test]
fn a_tiny_or_broken_room_gives_no_panic_and_no_nan() {
    let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 30.0));
    let card = zone_rect(tiny, 300.0).expect("a card rect");
    assert!(card.is_finite(), "finite: {card:?}");
    assert_eq!(card.height(), MIN_HEIGHT, "the least panel height");
    assert_eq!(card.width(), MIN_WIDTH, "the least panel width");
    assert_eq!(card.bottom(), tiny.bottom(), "still on the room's lower edge");
    let nan = zone_rect(room(), f32::NAN).expect("a card rect");
    assert!(nan.is_finite() && nan.height() == MIN_HEIGHT, "a NaN height is the least height: {nan:?}");
    assert!(zone_rect(Rect::NOTHING, 200.0).is_none(), "no room, no card");
    assert!(zone_rect(Rect::from_min_max(pos2(f32::NAN, 0.0), pos2(10.0, 10.0)), 200.0).is_none());
    assert!(zone_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 100.0)), 200.0).is_none(), "an empty room");
}

#[test]
fn a_card_on_the_lower_edge_of_the_view_snaps() {
    let r = room();
    let low = Rect::from_min_size(pos2(500.0, r.bottom() - 200.0 + SNAP / 2.0), vec2(300.0, 200.0));
    assert!(on_band(r, low), "its lower edge is on the band");
    let high = Rect::from_min_size(pos2(500.0, r.top() + 50.0), vec2(300.0, 200.0));
    assert!(!on_band(r, high), "a card in the middle of the view floats");
    let aside = Rect::from_min_size(pos2(1100.0, r.bottom() - 200.0), vec2(200.0, 200.0));
    assert!(!on_band(r, aside), "a card over the right column does not snap");
    assert!(!on_band(r, Rect::NAN), "a NaN card does not snap");
}

#[test]
fn shrink_takes_width_from_the_widest_column_first() {
    assert_eq!(shrink(&[300.0, 200.0], 100.0, 160.0), vec![200.0, 200.0]);
    assert_eq!(shrink(&[300.0, 200.0], 150.0, 160.0), vec![175.0, 175.0]);
    assert_eq!(shrink(&[300.0, 200.0], 1_000.0, 160.0), vec![160.0, 160.0], "never under the least width");
    assert_eq!(shrink(&[300.0], 0.0, 160.0), vec![300.0], "no deficit, no change");
    assert_eq!(shrink(&[300.0], f32::NAN, 160.0), vec![300.0], "a NaN deficit changes nothing");
    assert_eq!(shrink(&[f32::INFINITY], 50.0, 160.0), vec![f32::INFINITY], "a broken width is left alone");
    assert!(shrink(&[], 50.0, 160.0).is_empty());
}

/// #7534, the maintainer's test: a panel in the bottom row spans the whole
/// window (it was 900 points at most for each panel but Issues), while a
/// side column keeps its old 900-point bound.
#[test]
fn each_panel_spans_the_bottom_row_and_side_columns_keep_their_bound() {
    let registry = engine::registry().expect("the registry");
    for tab in [Tab::OperationGraph, Tab::Browser, Tab::Properties, Tab::Machines, Tab::AiChat, Tab::DebugInfo, Tab::Issues] {
        let kind: PanelKind = engine::kind_of(&tab).expect("a panel kind");
        let spec = registry.get(&kind).expect("registered");
        let (_, most) = spec.size_bounds(Zone::Bottom);
        assert!(most.width >= BOTTOM_MAX_WIDTH, "{} spans the bottom row", tab.title());
        for zone in [Zone::Left, Zone::Right, Zone::Bottom, Zone::Floating] {
            assert!(spec.allowed_zones.contains(&zone), "{} can go to {zone:?}", tab.title());
        }
    }
    const { assert!(MAX_WIDTH < BOTTOM_MAX_WIDTH, "the side bound stays the narrower one") };
}
