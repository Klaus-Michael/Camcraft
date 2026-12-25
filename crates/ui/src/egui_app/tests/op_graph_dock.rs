//! #7534, the maintainer's test of PR #7568: the Operation graph opens in
//! the zone below the 3D view (wide and low, a third of the view's height,
//! between the side columns, over the status strip) and pushes no column;
//! in the bottom row a panel spans the whole window above the status strip;
//! a floating card dropped on the view's lower edge snaps below the view,
//! resizes by its top edge and floats again when dragged away; the view
//! keeps its least size when a column grows; a setup of the older builds
//! loads as it was, and a setup with the new zone keeps it.
//! Provenance: our own tests over our own workspace seam.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::workspace::{Side, VIEW_MIN_HEIGHT, VIEW_MIN_WIDTH};
use crate::state::{LayoutRequest, Panel};

const GAP: f32 = crate::egui_app::workspace::CARD_GAP;

fn with_setting() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.debug_op_graph = true;
    h.run_steps(3);
    h
}

fn show_graph(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.layout_request = Some(LayoutRequest::Show(Panel::OperationGraph));
    h.run_steps(4);
}

fn rect(h: &Harness<'static, ShellUi>, tab: &Tab) -> egui::Rect {
    h.state().dock.rect_of(tab).unwrap_or_else(|| panic!("{} is laid out", tab.title()))
}

/// The top of the status strip: its "Debug info" door is its lowest button.
fn strip_top(h: &Harness<'static, ShellUi>) -> f32 {
    h.query_all_by_role_and_label(Role::Button, "Debug info")
        .map(|n| n.rect().top())
        .fold(f32::MIN, f32::max)
}

#[test]
fn the_graph_opens_below_the_view_and_pushes_no_column() {
    let mut h = with_setting();
    let (b0, p0, v0) = (rect(&h, &Tab::Browser), rect(&h, &Tab::Properties), rect(&h, &Tab::Viewport));
    show_graph(&mut h);
    assert!(h.state().dock.is_below_view(&Tab::OperationGraph), "the default place is below the view");
    let (b, p, v, g) = (rect(&h, &Tab::Browser), rect(&h, &Tab::Properties), rect(&h, &Tab::Viewport), rect(&h, &Tab::OperationGraph));
    assert_eq!((b, p), (b0, p0), "the side columns do not move");
    assert!((v.width() - v0.width()).abs() < 1.0, "the view keeps its width: {v0:?} -> {v:?}");
    assert!((g.left() - (b.right() + GAP)).abs() < 1.0 && (g.right() - (p.left() - GAP)).abs() < 1.0, "between the columns: {g:?}");
    assert!((g.top() - (v.bottom() + GAP)).abs() < 1.0, "directly under the view: {g:?} {v:?}");
    assert!((g.bottom() - v0.bottom()).abs() < 1.0, "on the old lower edge of the view: {g:?} {v0:?}");
    assert!(g.bottom() <= strip_top(&h), "over the status strip: {g:?}");
    let third = v0.height() / 3.0;
    assert!((g.height() - third).abs() < 0.15 * third, "about a third of the view's height: {} of {}", g.height(), v0.height());
    assert!(g.width() > 2.0 * g.height(), "wide and low: {g:?}");
}

#[test]
fn the_bottom_row_spans_the_whole_window_over_the_status_strip() {
    let mut h = with_setting();
    show_graph(&mut h);
    h.state_mut().dock.close(&Tab::OperationGraph);
    h.state_mut().dock.place_bottom(Tab::OperationGraph);
    h.run_steps(4);
    assert!(!h.state().dock.is_below_view(&Tab::OperationGraph));
    let (b, p, g) = (rect(&h, &Tab::Browser), rect(&h, &Tab::Properties), rect(&h, &Tab::OperationGraph));
    assert!((g.left() - b.left()).abs() < 1.0 && (g.right() - p.right()).abs() < 1.0, "the whole width: {g:?} {b:?} {p:?}");
    assert!(g.top() > b.bottom() && g.top() > p.bottom(), "the columns stand on it: {g:?}");
    assert!(g.bottom() <= strip_top(&h), "over the status strip: {g:?}");
}

#[test]
fn the_graph_goes_to_each_zone() {
    let mut h = with_setting();
    show_graph(&mut h);
    let dock = &mut h.state_mut().dock;
    dock.close(&Tab::OperationGraph);
    dock.split_pane(&Tab::Properties, Side::Below, 0.5, Tab::OperationGraph);
    h.run_steps(3);
    let g = rect(&h, &Tab::OperationGraph);
    assert!((g.left() - rect(&h, &Tab::Properties).left()).abs() < 1.0, "in the right column: {g:?}");
    h.state_mut().dock.close(&Tab::OperationGraph);
    h.state_mut().dock.float(Tab::OperationGraph, None);
    h.run_steps(3);
    assert_eq!(h.state().dock.floats().len(), 1, "floating");
    assert!(!h.state().dock.is_below_view(&Tab::OperationGraph));
    h.state_mut().dock.close(&Tab::OperationGraph);
    show_graph(&mut h);
    assert!(h.state().dock.is_below_view(&Tab::OperationGraph), "a new open goes below the view again");
}

#[test]
fn a_card_dropped_on_the_lower_edge_of_the_view_snaps_and_resizes_by_its_top_edge() {
    let mut h = with_setting();
    let v = rect(&h, &Tab::Viewport);
    h.state_mut().dock.float(Tab::DebugInfo, Some(egui::Rect::from_min_size(v.min + egui::vec2(40.0, 40.0), egui::vec2(300.0, 180.0))));
    h.run_steps(3);
    assert!(!h.state().dock.is_below_view(&Tab::DebugInfo), "a new float stays where it is put");
    let drop = egui::Rect::from_min_size(egui::pos2(v.center().x - 150.0, v.bottom() - 170.0), egui::vec2(300.0, 180.0));
    h.state_mut().dock.move_float(&Tab::DebugInfo, drop);
    h.run_steps(3);
    assert!(h.state().dock.is_below_view(&Tab::DebugInfo), "dropped on the band, it snaps");
    let card = rect(&h, &Tab::DebugInfo);
    assert!((card.width() - v.width()).abs() < 1.0 && (card.bottom() - v.bottom()).abs() < 1.0, "it takes the zone: {card:?} {v:?}");
    // A drag of its top edge: the lower edge stays, the height changes.
    let taller = egui::Rect::from_min_max(egui::pos2(card.left(), card.top() - 60.0), card.max);
    h.state_mut().dock.move_float(&Tab::DebugInfo, taller);
    h.run_steps(3);
    let resized = rect(&h, &Tab::DebugInfo);
    assert!(h.state().dock.is_below_view(&Tab::DebugInfo), "still below the view");
    assert!((resized.height() - taller.height()).abs() < 1.0 && (resized.bottom() - card.bottom()).abs() < 1.0, "{card:?} -> {resized:?}");
    // A drag away from the band makes it a free float again.
    let away = egui::Rect::from_min_size(v.min + egui::vec2(60.0, 30.0), egui::vec2(300.0, 180.0));
    h.state_mut().dock.move_float(&Tab::DebugInfo, away);
    h.run_steps(3);
    assert!(!h.state().dock.is_below_view(&Tab::DebugInfo), "it floats again");
    assert_eq!(h.state().dock.floats().len(), 1);
}

#[test]
fn the_view_keeps_its_least_size_when_columns_and_the_graph_grow() {
    let mut h = with_setting();
    show_graph(&mut h);
    h.state_mut().dock.set_width(&Tab::Browser, 900.0);
    h.state_mut().dock.set_width(&Tab::Properties, 900.0);
    h.run_steps(4);
    let v = rect(&h, &Tab::Viewport);
    assert!(v.width() >= VIEW_MIN_WIDTH - 1.0, "the view keeps its least width: {v:?}");
    let g = rect(&h, &Tab::OperationGraph);
    h.state_mut().dock.move_float(&Tab::OperationGraph, egui::Rect::from_min_max(egui::pos2(g.left(), 0.0), g.max));
    h.run_steps(4);
    let v = rect(&h, &Tab::Viewport);
    assert!(v.height() >= VIEW_MIN_HEIGHT - 1.0, "the view keeps its least height: {v:?}");
    assert!(h.state().dock.is_below_view(&Tab::OperationGraph), "a drag of its top edge keeps it below the view");
}

#[test]
fn setups_of_older_builds_load_as_they_were_and_the_new_zone_is_saved() {
    // The placement of PR #7568: the graph as a tab beside Properties.
    let mut old = Workspace::default_layout();
    old.add_tab_beside(&Tab::Properties, Tab::OperationGraph);
    let saved = old.save().expect("saved");
    let back = Workspace::load(&saved).expect("loads");
    assert_eq!(back.arrangement(), old.arrangement(), "an older setup loads unchanged");
    assert!(!back.is_below_view(&Tab::OperationGraph));
    for name in ["default", "machines_floating", "debug_below_properties"] {
        let ws = Workspace::load(&workspace::old_setup(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!ws.is_below_view(&Tab::Machines) && !ws.is_below_view(&Tab::DebugInfo), "{name}: no card moves below the view");
    }
    let mut h = with_setting();
    show_graph(&mut h);
    let saved = h.state().dock.save().expect("saved");
    let back = Workspace::load(&saved).expect("loads");
    assert!(back.is_below_view(&Tab::OperationGraph), "the zone is kept in the setup");
}
