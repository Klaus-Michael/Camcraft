//! #6442: a refusal that names its field gives its Issues row one primary
//! action. The click shows Properties, selects the operation, opens the
//! group, and the field's row takes the find request; it writes no value
//! and adds no undo step. A refusal without a usable field keeps Regenerate.
//! Gate map: covers ui::egui_app::issues_card (rows, refusal_field),
//! ui::operation_state and ui::egui_app::layout (field_find).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui_kittest::kittest::Queryable;

use super::super::pane_fold::{seeded, H};
use super::*;
use crate::egui_app::layout::field_find;
use crate::egui_app::op_tabs::SEC_GEO;
use camcraft_app::commands::CommandError;
use camcraft_app::operation::{KindInfo, OpType};

/// The seed's Contour1, refused with `err`. (A 2D Chamfer on the seed's end
/// mill is "blocked" by the tool law, so the seed's kind is used; the
/// Chamfer page is pinned by `the_chamfer_page_draws_the_side_row`.)
fn refused(err: CommandError) -> H {
    let mut h = seeded();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    h
}

fn field_error() -> CommandError {
    CommandError::MachiningField { msg: "Contour1: the side is undecided".into(), field: "Side" }
}

fn draft(h: &H) -> String {
    format!("{:?}", h.state().state.op_ui.params)
}

#[test]
fn a_refusal_that_names_its_field_gives_a_show_field_row_not_regenerate() {
    let h = refused(field_error());
    let failed: Vec<_> = rows_of(&h).into_iter().filter(|r| r.level == Level::Failed).collect();
    assert_eq!(failed.len(), 1, "one failed row: {failed:?}");
    assert_eq!(failed[0].fix, Fix::Correct("Contour1".into()));
    assert_eq!(failed[0].fix.label(), "Show field");
}

#[test]
fn a_refusal_without_a_field_keeps_regenerate() {
    let h = refused(CommandError::Machining("Contour1: the test refuses it".into()));
    let failed: Vec<_> = rows_of(&h).into_iter().filter(|r| r.level == Level::Failed).collect();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].fix, Fix::Regenerate("Contour1".into()));
}

/// Clear the selection and point the pane elsewhere, so the click must
/// bring both back.
fn elsewhere(h: &mut H) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(crate::state::CommandKind::Select(None));
    crate::actions::target(st, crate::state::UiTarget::Wcs);
    h.run_steps(3);
    assert!(h.state().state.selected_names().is_empty(), "the start selects nothing");
}

/// Click Show field; return how many requests a row took.
fn click_show_field(h: &mut H) -> u64 {
    let before = field_find::hits();
    h.get_by_label("Show field").click();
    h.run_steps(6);
    field_find::hits() - before
}

/// The click opens the operation at Side and changes nothing.
#[test]
fn show_field_opens_the_operation_at_the_side_row_and_writes_nothing() {
    let mut h = refused(field_error());
    open_card(&mut h);
    elsewhere(&mut h);
    let done = h.state().state.history.done_len();
    h.state_mut().state.op_tab = 3; // elsewhere: the click must bring Geometry
    assert_eq!(click_show_field(&mut h), 1, "the Side row itself took the request");
    let st = &h.state().state;
    assert_eq!(st.selected_names(), vec!["Contour1".to_owned()], "the operation is selected");
    assert!(matches!(st.pane_target(), crate::state::UiTarget::Operation(n) if n == "Contour1"), "the operation is open");
    assert_eq!(st.op_tab, SEC_GEO, "the section of the field is open");
    assert_eq!(st.history.done_len(), done, "no undo step: selecting is not on the timeline");
    assert!(st.pending.is_empty(), "no command is left queued");
    assert_eq!(field_find::open_requests(&h.ctx), 0, "no request is left");
    assert_eq!(crate::egui_app::issues_card::refusal_field::open_wants(&h.ctx), 0, "no click waits");
    let w = &st.world;
    let e = model::find_by_name(w, "Contour1").expect("op");
    assert_eq!(format!("{:?}", model::operation_of(w, &e).expect("op").params), draft(&h), "the draft equals the stored operation");
    assert!(camcraft_app::operation::failure_of(w, &e).is_some(), "the record stays until the inputs change");
}

/// A folded Properties pane opens, and the row still takes the request.
#[test]
fn show_field_opens_a_folded_properties_pane() {
    let mut h = refused(field_error());
    open_card(&mut h);
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(2);
    assert_eq!(click_show_field(&mut h), 1, "the Side row took the request");
    assert!(!h.state().dock.is_folded(&Tab::Properties), "the pane opened");
}

/// The Geometry group opens also when `op_tab` already names it but the
/// user folded it.
#[test]
fn show_field_opens_a_folded_geometry_group() {
    let mut h = refused(field_error());
    open_card(&mut h);
    {
        let st = &mut h.state_mut().state;
        st.op_tab = SEC_GEO;
        st.op_groups.set_open(OpType::Contour, SEC_GEO, false);
    }
    h.run_steps(3);
    assert!(!h.state().state.op_groups.is_open(OpType::Contour, SEC_GEO), "the start: Geometry folded");
    assert_eq!(click_show_field(&mut h), 1, "the Side row took the request");
    assert!(h.state().state.op_groups.is_open(OpType::Contour, SEC_GEO), "the group opened");
}

/// A loaded key that the page of this kind does not draw keeps Regenerate:
/// the row and the click use one lookup.
#[test]
fn a_key_without_a_row_on_this_kind_keeps_regenerate() {
    let mut h = refused(field_error());
    {
        let st = &mut h.state_mut().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        let mut f = camcraft_app::operation::failure_of(&st.world, &e).expect("record");
        f.field = Some("Stepdown".into());
        e.entity_view(&st.world).set(f);
    }
    h.run_steps(2);
    let failed: Vec<_> = rows_of(&h).into_iter().filter(|r| r.level == Level::Failed).collect();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].fix, Fix::Regenerate("Contour1".into()));
}

/// A still frame reads the field without an allocation: the state of a
/// record with a field costs what the same record without it costs, and
/// the row's lookup borrows the operation.
#[test]
fn a_still_frame_reads_the_field_without_an_allocation() {
    use crate::chamfer_side_viz::tests::allocs;
    use crate::operation_state::OperationState;
    let mut h = refused(field_error());
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    let with = allocs(|| {
        let _ = OperationState::of(&st.world, &e);
    });
    let lookup = allocs(|| {
        let _ = crate::egui_app::issues_card::refusal_field::target(&st.world, &e, "Side");
    });
    let mut f = camcraft_app::operation::failure_of(&st.world, &e).expect("record");
    f.field = None;
    e.entity_view(&st.world).set(f);
    let without = allocs(|| {
        let _ = OperationState::of(&st.world, &e);
    });
    assert_eq!(with, without, "the field adds no allocation");
    assert_eq!(lookup, 0, "the lookup clones nothing");
}

/// A stored spot is looked at.
#[test]
fn show_field_frames_the_stored_spot() {
    let at = camcraft_app::geometry::Point3::new(12.0, 34.0, -5.0);
    // A spot rides MachiningAt; the field rides MachiningField: one record
    // holds both only when a generator raises both, so the spot is set on
    // the stored record directly.
    let mut h = refused(field_error());
    {
        let st = &mut h.state_mut().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        let mut f = camcraft_app::operation::failure_of(&st.world, &e).expect("record");
        f.at = Some([at.x, at.y, at.z]);
        e.entity_view(&st.world).set(f);
        st.cam.target = [0.0, 0.0, 0.0];
    }
    open_card(&mut h);
    h.get_by_label("Show field").click();
    h.run_steps(4);
    assert_eq!(h.state().state.cam.target, [12.0, 34.0, -5.0]);
}

/// A record without a spot leaves the camera where it was.
#[test]
fn show_field_without_a_spot_leaves_the_camera() {
    let mut h = refused(field_error());
    h.state_mut().state.cam.target = [7.0, 8.0, 9.0];
    open_card(&mut h);
    h.get_by_label("Show field").click();
    h.run_steps(4);
    assert_eq!(h.state().state.cam.target, [7.0, 8.0, 9.0]);
}

/// The row that the refusal table names is drawn by the Chamfer page, on the
/// section that the table names (the draft is retyped as the ribbon search
/// test does).
#[test]
fn the_chamfer_page_draws_the_side_row() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Operation("Contour1".into()));
    h.run_steps(4);
    let k = KindInfo::ALL.iter().position(|k| k.ty == OpType::Chamfer2D).expect("the kind");
    {
        let st = &mut h.state_mut().state;
        st.op_ui.params = crate::operations::retype(&st.op_ui.params, k);
        st.op_tab = SEC_GEO;
    }
    h.run_steps(4);
    assert_eq!(h.state().state.op_ui.params.kind(), OpType::Chamfer2D, "the draft is a Chamfer");
    assert!(h.query_all_by_label_contains("Chamfer width").next().is_some(), "the page is the Chamfer page");
    assert!(h.query_all_by_label_contains("Side").next().is_some(), "the Chamfer page draws the Side row");
}
