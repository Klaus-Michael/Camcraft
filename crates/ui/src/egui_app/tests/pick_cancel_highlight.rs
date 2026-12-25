//! #6907: cancelling any of the six remaining viewport pickers (hole,
//! plane, axis, WCS, locate, measure) — or hitting a direct cancel/close
//! bypass — clears the viewport pick highlight (`hover` and `hover_mesh`)
//! at once, while disarming an unarmed or already-paused picker keeps the
//! live pointer highlight.
//! Provenance: our own picker-cancel law tests over our own UI state and
//! shell; no vendor material consulted.

use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::operation::GeoSel;
use camcraft_app::pick::InPlaneAxis;

use super::*;
use crate::state::HoverHit;

fn light_hover(st: &mut State) {
    st.hover = Some(HoverHit {
        entity: "Block".into(),
        facet: 0,
        feature: Some(FeatureSel::Face(1)),
    });
    st.hover_mesh = Some(Triangle::new(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    ));
}

fn no_hover(st: &State) -> bool {
    st.hover.is_none() && st.hover_mesh.is_none()
}

fn has_hover(st: &State) -> bool {
    st.hover.is_some() && st.hover_mesh.is_some()
}

#[test]
fn hole_pick_cancel_and_close_clear_highlight_while_unarmed_keeps_hover() {
    let mut st = State::new();

    crate::hole_pick::arm(&mut st);
    light_hover(&mut st);
    crate::hole_pick::toggle(&mut st);
    assert!(!st.op_ui.picks.holes, "toggle disarms the hole picker");
    assert!(no_hover(&st), "cancelling hole pick clears hover and hover_mesh");

    crate::hole_pick::arm(&mut st);
    light_hover(&mut st);
    st.close_property_editor();
    assert!(!st.op_ui.picks.holes, "closing the property editor disarms hole pick");
    assert!(no_hover(&st), "closing the property editor while hole pick is armed clears highlight");

    light_hover(&mut st);
    crate::hole_pick::disarm(&mut st);
    assert!(has_hover(&st), "unarmed hole_pick::disarm keeps the live hover");
    st.close_property_editor();
    assert!(has_hover(&st), "close_property_editor while hole pick is unarmed keeps live hover");
}

#[test]
fn plane_pick_cancel_and_pause_clear_highlight_while_paused_or_unarmed_keeps_hover() {
    let mut st = State::new();

    crate::plane_pick::arm(&mut st, "Setup1");
    light_hover(&mut st);
    crate::plane_pick::disarm(&mut st);
    assert!(st.plane_pick.is_none(), "disarm drops the plane draft");
    assert!(no_hover(&st), "cancelling plane pick clears hover and hover_mesh");

    crate::plane_pick::arm(&mut st, "Setup1");
    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(st.plane_pick.as_ref().is_some_and(|d| !d.picking), "disarm_hidden pauses plane pick");
    assert!(no_hover(&st), "pausing an armed plane pick clears highlight");

    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(has_hover(&st), "disarm_hidden on an already-paused plane pick keeps live hover");
    crate::plane_pick::disarm(&mut st);
    assert!(st.plane_pick.is_none(), "disarm drops the paused plane draft");
    assert!(has_hover(&st), "disarming a paused plane draft keeps live hover");

    light_hover(&mut st);
    crate::plane_pick::disarm(&mut st);
    assert!(has_hover(&st), "unarmed plane_pick::disarm keeps live hover");
}

#[test]
fn axis_pick_cancel_clear_axes_and_hidden_clear_highlight_while_paused_keeps_hover() {
    let mut st = State::new();

    crate::axis_pick::arm(&mut st, "Setup1", InPlaneAxis::X);
    light_hover(&mut st);
    crate::axis_pick::disarm(&mut st);
    assert!(st.axis_pick.as_ref().is_some_and(|d| d.picking.is_none()), "disarm stops axis picking");
    assert!(no_hover(&st), "cancelling axis pick clears hover and hover_mesh");

    light_hover(&mut st);
    crate::axis_pick::disarm(&mut st);
    assert!(has_hover(&st), "disarm on an already-paused axis draft keeps live hover");

    crate::axis_pick::arm(&mut st, "Setup1", InPlaneAxis::Y);
    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(st.axis_pick.as_ref().is_some_and(|d| d.picking.is_none()), "disarm_hidden stops hidden axis pick");
    assert!(no_hover(&st), "disarm_hidden on an armed axis pick clears highlight");

    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(has_hover(&st), "disarm_hidden on an already-paused axis draft keeps live hover");

    // Clear axes button in setup_axis_pick clears highlight when armed and keeps live hover when paused.
    let mut s = State::new();
    s.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    s.drain_actions();
    crate::axis_pick::arm(&mut s, "Setup1", InPlaneAxis::X);
    crate::axis_pick::draft_for(&mut s, "Setup1")
        .slot(InPlaneAxis::X)
        .picks
        .push(GeoSel { entity: "Block".into(), feature: FeatureSel::Chain(1) });
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 400.0)).build_ui_state(
        |ui, st: &mut State| {
            crate::egui_app::setup_axis_pick::rows(ui, st, "Setup1");
        },
        s,
    );
    h.run();
    h.get_by_label("Clear axes").hover();
    h.run();
    light_hover(h.state_mut());
    h.get_by_label("Clear axes").click();
    h.run_steps(2);
    assert!(h.state().axis_pick.is_none(), "Clear axes drops the draft");
    assert!(no_hover(h.state()), "Clear axes while armed clears hover and hover_mesh");

    {
        let st = h.state_mut();
        let d = crate::axis_pick::draft_for(st, "Setup1");
        d.picking = None;
        d.slot(InPlaneAxis::X)
            .picks
            .push(GeoSel { entity: "Block".into(), feature: FeatureSel::Chain(1) });
    }
    h.run();
    h.get_by_label("Clear axes").hover();
    h.run();
    light_hover(h.state_mut());
    h.get_by_label("Clear axes").click();
    h.run_steps(2);
    assert!(h.state().axis_pick.is_none(), "Clear axes drops the paused draft");
    assert!(has_hover(h.state()), "Clear axes while paused keeps live hover");
}

#[test]
fn wcs_pick_cancel_and_pause_clear_highlight_while_paused_or_unarmed_keeps_hover() {
    let mut st = State::new();

    crate::wcs_pick::arm(&mut st, "Setup1");
    light_hover(&mut st);
    crate::wcs_pick::disarm(&mut st);
    assert!(st.wcs_pick.is_none(), "disarm drops the WCS draft");
    assert!(no_hover(&st), "cancelling WCS pick clears hover and hover_mesh");

    crate::wcs_pick::arm(&mut st, "Setup1");
    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(st.wcs_pick.as_ref().is_some_and(|d| !d.picking), "disarm_hidden pauses WCS pick");
    assert!(no_hover(&st), "pausing an armed WCS pick clears highlight");

    light_hover(&mut st);
    crate::axis_pick::disarm_hidden(&mut st);
    assert!(has_hover(&st), "disarm_hidden on an already-paused WCS pick keeps live hover");
    crate::wcs_pick::disarm(&mut st);
    assert!(st.wcs_pick.is_none(), "disarm drops the paused WCS draft");
    assert!(has_hover(&st), "disarming a paused WCS draft keeps live hover");

    light_hover(&mut st);
    crate::wcs_pick::disarm(&mut st);
    assert!(has_hover(&st), "unarmed wcs_pick::disarm keeps live hover");
}

#[test]
fn locate_pick_cancel_clears_highlight_and_unarmed_keeps_hover() {
    let mut st = State::new();

    crate::locate_pick::arm(&mut st, "Vise", None);
    light_hover(&mut st);
    crate::locate_pick::disarm(&mut st);
    assert!(st.locate_pick.is_none(), "disarm drops the locate draft");
    assert!(no_hover(&st), "cancelling locate pick clears hover and hover_mesh");

    light_hover(&mut st);
    crate::locate_pick::disarm(&mut st);
    assert!(has_hover(&st), "unarmed locate_pick::disarm keeps live hover");
}

#[test]
fn measure_pick_cancel_clears_highlight_and_unarmed_keeps_hover() {
    let mut st = State::new();

    crate::measure_pick::arm(&mut st);
    light_hover(&mut st);
    crate::measure_pick::disarm(&mut st);
    assert!(!crate::measure_pick::collecting(&st), "disarm closes the measure picker");
    assert!(no_hover(&st), "cancelling measure pick clears hover and hover_mesh");

    light_hover(&mut st);
    crate::measure_pick::disarm(&mut st);
    assert!(has_hover(&st), "unarmed measure_pick::disarm keeps live hover");
}
