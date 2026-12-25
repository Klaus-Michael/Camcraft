//! #6137: every Recipes-tab edit that sets the feed is judged by the
//! tool's stated maximum chip load (and the machine's stated limits), as
//! an rpm or flute edit is. The Chip load field, the Feed column and the
//! base row's Feed: a value over the limit is refused by name and put
//! back, never clamped. The reviewer's probe (limit 0.0501 mm, the Brass
//! row's chip load dragged from 0.05 to 0.09) is the first pin.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests over the AccessKit tree; no
//! HSMWorks material involved.

use super::super::tool_library_editor::{H, draft, library_window};
use super::super::*;
use super::{brass, field_name, open};
use crate::egui_app::tool_library_dialog::recipes_speeds::FZ;
use egui::accesskit::Role;

fn has_text(h: &H, needle: &str) -> bool {
    library_window(h).query_all_by_label_contains(needle).next().is_some()
}

/// Drag the field at `at` by `dx` px.
fn drag_by(h: &mut H, at: egui::Pos2, dx: f32) {
    h.drag_at(at);
    h.run_steps(1);
    h.hover_at(at + egui::Vec2::new(dx, 0.0));
    h.run_steps(1);
    h.drop_at(at + egui::Vec2::new(dx, 0.0));
    h.run_steps(3);
}

/// The Brass row (8000 rpm, 1200 mm/min) on a 3-flute mill: chip load 0.05 mm.
fn open_with_limit(h: &mut H, limit: f64) {
    open(h);
    assert_eq!(draft(h).flutes, Some(3), "the probe's mill has 3 flutes: chip load 1200 / (8000 x 3) = 0.05");
    draft(h).max_chip_load = Some(limit);
    h.run_steps(2);
}

fn brass_fz_field(h: &H) -> egui::Pos2 {
    library_window(h).get_by_role_and_label(Role::SpinButton, &field_name(FZ)).rect().center()
}

#[test]
fn a_chip_load_field_edit_over_the_tools_limit_is_refused_and_the_feed_stays() {
    let mut h = shell_harness();
    open_with_limit(&mut h, 0.0501);
    let at = brass_fz_field(&h);
    drag_by(&mut h, at, 40.0);
    let row = brass(&mut h);
    assert_eq!((row.rpm, row.feed), (8000.0, 1200.0), "the chip load over the limit is put back: feed {}", row.feed);
    assert!(has_text(&h, "Refused: Chip load") && has_text(&h, "over the limit") && has_text(&h, "The feed stays"), "the refusal names the chip load and the limit");

    // Control: a chip load under the limit is taken (the field is not dead).
    let at = brass_fz_field(&h);
    drag_by(&mut h, at, -20.0);
    let row = brass(&mut h);
    assert!(row.feed < 1200.0 && row.feed > 0.0, "a chip load under the limit sets the feed: {}", row.feed);
    assert_eq!(row.rpm, 8000.0, "a chip load edit keeps the rpm");
}

#[test]
fn a_feed_column_edit_over_the_tools_limit_is_refused_and_put_back() {
    let mut h = shell_harness();
    // At the limit exactly: any higher feed gives a chip load over it.
    open_with_limit(&mut h, 0.05);
    let before = brass(&mut h);
    // The Brass row's Feed field: the lowest table Feed field above its Chip load field.
    let fz_y = brass_fz_field(&h).y;
    let at = library_window(&h)
        .get_all_by_role_and_label(Role::SpinButton, "Feed")
        .map(|n| n.rect().center())
        .filter(|p| p.y < fz_y)
        .max_by(|a, b| a.y.total_cmp(&b.y));
    let Some(at) = at else { panic!("the Brass row has a Feed field") };
    drag_by(&mut h, at, 40.0);
    assert_eq!(brass(&mut h), before, "the Brass row's feed over the limit is put back");
    assert!(has_text(&h, "Refused: Chip load") && has_text(&h, "over the limit") && has_text(&h, "The feed stays"), "the refusal names the chip load");

    // Control: with no limit stated the same edit is taken.
    draft(&mut h).max_chip_load = None;
    h.run_steps(2);
    drag_by(&mut h, at, 40.0);
    assert!(brass(&mut h).feed > 1200.0, "no limit: the feed edit is taken ({})", brass(&mut h).feed);
}

#[test]
fn a_base_feed_edit_over_the_tools_limit_is_refused_and_put_back() {
    let mut h = shell_harness();
    open(&mut h);
    {
        let d = draft(&mut h);
        d.rpm = 8000.0;
        d.feed = 1200.0;
        d.flutes = Some(3);
        d.max_chip_load = Some(0.05);
    }
    h.run_steps(2);
    let name = format!("Feed ({})", h.state().state.units().feed_suffix());
    let lowest = |h: &H| {
        library_window(h)
            .get_all_by_role_and_label(Role::SpinButton, &name)
            .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
            .map(|n| n.rect().center())
    };
    // The base row can stand below the visible part of the tab: scroll to it first.
    if let Some(n) = library_window(&h)
        .get_all_by_role_and_label(Role::SpinButton, &name)
        .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
    {
        n.scroll_to_me();
    }
    h.run_steps(4);
    let Some(at) = lowest(&h) else { panic!("the Recipes tab has a base {name} field") };
    drag_by(&mut h, at, 40.0);
    assert_eq!((draft(&mut h).rpm, draft(&mut h).feed), (8000.0, 1200.0), "the base feed over the limit is put back");
    assert!(has_text(&h, "Refused: Chip load") && has_text(&h, "over the limit") && has_text(&h, "The feed stays"), "the refusal names the chip load");

    // Control: with no limit stated the same edit is taken.
    draft(&mut h).max_chip_load = None;
    h.run_steps(2);
    let Some(at) = lowest(&h) else { panic!("the base {name} field stands") };
    drag_by(&mut h, at, 40.0);
    assert!(draft(&mut h).feed > 1200.0, "no limit: the base feed edit is taken ({})", draft(&mut h).feed);
}
