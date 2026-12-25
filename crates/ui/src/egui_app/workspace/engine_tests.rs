//! The panel engine's font and margin rules (#5229; pre-review of #5484,
//! nit 1): fonts with an empty weight family get it bound to the regular
//! faces; fonts with no regular face are refused by name, so the cards
//! never draw blank in a busy repaint loop.
//! Gate map: covers ui::egui_app::workspace::engine.
//! Provenance: our own tests over the kit's public type-face API.

use egui::{FontDefinitions, FontFamily};
use solidcraft_ui_kit::type_face::sans_families;

use solidcraft_panel_layout::Zone;

use super::{bind_weights, body_margin, kind_of, registry, spec, weights_bound};
use crate::egui_app::shell::Tab;

#[test]
fn an_empty_weight_family_is_bound_to_the_regular_faces() {
    let mut fonts = FontDefinitions::default();
    for family in sans_families() {
        if family != FontFamily::Proportional {
            fonts.families.insert(family, Vec::new());
        }
    }
    assert!(!weights_bound(&fonts), "an empty family binds nothing");
    let bound = bind_weights(fonts).expect("the regular faces bind the weights");
    assert!(weights_bound(&bound));
    let regular = bound.families.get(&FontFamily::Proportional).cloned();
    for family in sans_families() {
        assert_eq!(bound.families.get(&family).cloned(), regular, "{family:?} draws with the regular faces");
    }
}

#[test]
fn fonts_without_a_regular_face_are_refused_by_name() {
    let mut fonts = FontDefinitions::default();
    fonts.families.insert(FontFamily::Proportional, Vec::new());
    for family in sans_families() {
        fonts.families.remove(&family);
    }
    let Err(why) = bind_weights(fonts) else { panic!("fonts with no regular face were bound") };
    assert!(why.contains("font"), "the refusal says why: {why}");
}

#[test]
fn the_card_page_margin_tops_up_the_kit_inset_at_the_sides() {
    let m = body_margin(egui::Margin::same(6));
    assert_eq!(m.top, 0, "no margin above: the kit's inset stands");
    assert!(m.bottom > 0 && m.bottom < 6, "a small margin below, less than the window margin");
    let t = solidcraft_theme::Tokens::get();
    assert!((f32::from(m.left) + t.space_4 - 6.0).abs() < 0.51, "the side margin with the kit's inset is the window margin");
}

/// #7534: the Operation graph is a normal panel of the registry: it docks
/// left, right and bottom, floats, closes, folds and joins a card as a tab,
/// with the same resize bounds as the side panels.
#[test]
fn the_operation_graph_is_a_dockable_resizable_panel() {
    let kind = kind_of(&Tab::OperationGraph).expect("a panel kind");
    let s = spec(&Tab::OperationGraph, kind);
    for zone in [Zone::Left, Zone::Right, Zone::Bottom, Zone::Floating] {
        assert!(s.allowed_zones.contains(&zone), "it can go to {zone:?}");
    }
    assert!(s.min_size.width < s.default_size.width && s.default_size.width < s.max_size.width, "the width resizes");
    assert!(s.min_size.height < s.max_size.height, "the height resizes");
    assert!(s.features.closable && s.features.collapsible && s.features.tabbable);
    assert!(registry().is_ok(), "the registry takes the new kind");
}
