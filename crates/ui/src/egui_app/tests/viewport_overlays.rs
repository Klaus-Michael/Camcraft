//! The viewport overlays of revD slice 5 (#5231): the Display pill is a
//! named toolbar whose Display button opens the same menu through the same
//! view-state flag as before; the hint line under it is named and reads the
//! mouse controls; the heights key card is named when an operation is open.
//! `assert_overlay_layout` is the coarse layout check that
//! `page_layout::layout_page_viewport` runs (#1953).
//! Provenance: our own tests over our own overlays; no vendor material.
//! Gate map: covers ui::egui_app::viewport_bar, ui::egui_app::viewport_hint,
//! ui::egui_app::viewport_layout, ui::egui_app::heights_key,
//! ui::egui_app::move_key.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::structural::painted;
use super::*;
use crate::egui_app::{heights_key, move_key, viewport_bar, viewport_hint, viewport_layout};

mod height_cylinders;
mod preparing_model;
mod stock_on_model;

/// The coarse layout of the overlays in the live shell: the pill and the
/// hint line in the viewport, the hint line under the pill, neither on the
/// view cube; the key card (when drawn) clear of the cube and the pill.
pub(super) fn assert_overlay_layout(h: &Harness<'static, ShellUi>) {
    let pane = super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport leaf");
    let cube = hud(h.state()).compass;
    let pill = h.get_by_role_and_label(Role::Toolbar, viewport_bar::PILL_LABEL).rect();
    let hint = h.get_by_role_and_label(Role::Label, viewport_hint::HINT_LABEL).rect();
    for (what, r) in [("pill", pill), ("hint line", hint)] {
        assert!(pane.contains(r.min) && pane.contains(r.max), "the {what} {r:?} is in the viewport {pane:?}");
        assert!(!r.intersects(cube), "the {what} {r:?} meets the view cube {cube:?}");
    }
    assert!(hint.top() >= pill.bottom(), "the hint line {hint:?} is under the pill {pill:?}");
    if let Some(key) = h.query_by_label(heights_key::KEY_LABEL).map(|n| n.rect()) {
        assert!(!key.intersects(cube) && !key.intersects(pill), "the key card {key:?} clears the cube and the pill");
        assert!(key.center().x < pane.center().x, "the key card is at the left");
    }
}

#[test]
fn the_display_pill_is_a_toolbar_and_its_display_button_flips_the_same_flag() {
    let mut h = shell_harness();
    h.run();
    let pill = h.get_by_role_and_label(Role::Toolbar, viewport_bar::PILL_LABEL).rect();
    let display = h.get_by_role_and_label(Role::Button, "Display menu").rect();
    assert!(pill.contains(display.center()), "the Display menu button is on the pill");
    assert!(!h.state().state.display_menu_open, "closed at the start");
    let p = hud(h.state()).nav_rect(viewport_hud::Nav::Display).center();
    click_viewport(&mut h, p);
    assert!(h.state().state.display_menu_open, "the pill's Display button opens the menu");
    assert!(h.state().state.pending.is_empty(), "view state, never a command");
}

#[test]
fn the_hint_line_is_named_and_reads_the_mouse_controls() {
    let mut h = shell_harness();
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, viewport_hint::HINT_LABEL).is_some(), "the hint line is named");
    let texts = painted(&h);
    assert!(
        texts.iter().any(|(t, _)| t == viewport_layout::LEGEND),
        "the hint line paints {:?}",
        viewport_layout::LEGEND
    );
}

#[test]
fn the_overlays_fit_at_the_minimum_window() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run();
    assert_overlay_layout(&h);
}

/// Slice 4 + 5 on #5888: the key card stands in the view, open or with the
/// Browser folded; the folded Browser is its header strip above the view,
/// so the card never meets it. #6191: the "20 px under the view top" pins
/// left (pixel only).
#[test]
fn the_key_card_starts_below_the_browser_strip_when_the_browser_is_folded() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let view_of = |h: &Harness<'static, ShellUi>| {
        let v = h.state().state.viewport_rect;
        egui::Rect::from_min_max(egui::pos2(v.0[0], v.0[1]), egui::pos2(v.1[0], v.1[1]))
    };
    let view = view_of(&h);
    let key = h.query_by_label(heights_key::KEY_LABEL).map(|n| n.rect()).expect("the key card of the open operation");
    assert!(view.contains_rect(key), "open: the card {key:?} stands in the view {view:?}");
    assert!(h.state_mut().dock.fold(&Tab::Browser), "the Browser folds");
    h.run_steps(5);
    let strip = super::layout::leaf_rect(&h.state().dock, &Tab::Browser).expect("the folded Browser keeps its strip");
    let view = view_of(&h);
    let key = h.query_by_label(heights_key::KEY_LABEL).map(|n| n.rect()).expect("the card stays with the Browser folded");
    assert!(key.top() >= strip.bottom(), "the card {key:?} starts below the Browser strip {strip:?}");
    assert!(!key.intersects(strip), "the card {key:?} does not meet the strip {strip:?}");
    assert!(view.contains_rect(key), "folded: the card {key:?} stands in the view {view:?}");
}

/// #5505: the move-type key and the heights key never stand together: with
/// an operation open the heights key is there and the move key is not, also
/// under Show all toolpaths.
#[test]
fn the_move_key_yields_to_the_heights_key_in_the_shell() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Operation("Contour1".into()));
    h.state_mut().state.show_all_paths = true;
    h.run_steps(3);
    assert!(h.query_by_label(heights_key::KEY_LABEL).is_some(), "the heights key of the open operation");
    assert!(h.query_by_label(move_key::KEY_LABEL).is_none(), "the move key yields while the Heights group is open");
}

/// #5505: with no operation open and paths shown (Show all toolpaths) the
/// move key draws in the shell and the heights key does not.
#[test]
fn the_move_key_draws_in_the_shell_when_paths_show_and_no_operation_is_open() {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::None);
    // The draft of the seeded shell's open operation outlives the target: clear it.
    h.state_mut().state.op_ui = Default::default();
    h.state_mut().state.show_all_paths = true;
    h.run_steps(3);
    assert!(h.state().state.op_ui.name.is_empty(), "no operation is open");
    assert!(h.query_by_label(heights_key::KEY_LABEL).is_none(), "no heights key without an open operation");
    assert!(h.query_by_label(move_key::KEY_LABEL).is_some(), "the move key draws for the shown paths");
    assert!(
        painted(&h).iter().any(|(t, _)| *t == move_key::title_text()),
        "the card paints its capital title"
    );
}

// #6367: the picked face on the heights key, at each view width.
mod picked_face_key;
