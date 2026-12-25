//! Heights-tab UI flow for Face floor stock (#4718, split from `heights_tests.rs`).

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::operation::OpParams;

use crate::egui_app::dialog_tests::{face, opened, page};
use crate::egui_app::op_tabs::SEC_HEIGHTS;
use crate::egui_app::test_harness::Harness;
use crate::state::State;

#[test]
fn face_with_stock_top_staging_preserves_its_saved_stepdown() {
    let mut params = face();
    if let OpParams::Face { stepdown, .. } = &mut params {
        *stepdown = Some(0.5);
    }
    let mut state = opened(params);
    state.op_tab = SEC_HEIGHTS;
    let mut harness = page(state);
    harness.run();

    let staging = harness.get_by_role_and_label(Role::CheckBox, "Stage down to Cut Z");
    assert_eq!(staging.accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    assert!(harness.query_by_label("Top Z (first cut level)").is_none());
    assert!(harness.query_by_role_and_label(Role::SpinButton, "Stepdown").is_some());
    assert!(matches!(harness.state().op_ui.params,
        OpParams::Face { top_z: None, stepdown: Some(0.5), .. }));

    harness.get_by_role_and_label(Role::CheckBox, "Set Top Z").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Top Z (first cut level)").is_some());
    assert!(matches!(harness.state().op_ui.params,
        OpParams::Face { top_z: Some(_), stepdown: Some(0.5), .. }));

    harness.get_by_role_and_label(Role::CheckBox, "Set Top Z").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Top Z (first cut level)").is_none());
    assert!(matches!(harness.state().op_ui.params,
        OpParams::Face { top_z: None, stepdown: Some(0.5), .. }));
}

#[test]
fn face_floor_stock_guides_a_draft_through_top_z_and_apply() {
    const FLOOR_STOCK: &str = "Floor stock";
    const TOP_Z: &str = "Top Z (first cut level)";
    const REFUSAL: &str = "Face floor stock requires Top Z. Set Top Z to use floor stock.";

    let mut state = opened(face());
    state.op_tab = SEC_HEIGHTS;
    let mut harness = page(state);
    harness.run();
    let type_allowance = |h: &mut Harness<'static, State>, value| {
        h.get_by_role_and_label(Role::SpinButton, FLOOR_STOCK).click();
        h.run();
        h.get_by_role_and_label(Role::SpinButton, FLOOR_STOCK).type_text(value);
        h.run();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    };

    assert!(harness.query_by_label(TOP_Z).is_none());
    type_allowance(&mut harness, "0.5");
    assert_eq!(harness.state().op_ui.params.floor_stock(), Some(0.5));
    assert!(harness.query_by_label(REFUSAL).is_some(), "show the named reason beside the field");

    harness.get_by_role_and_label(Role::CheckBox, "Stage down to Cut Z").click();
    harness.run_steps(2);
    assert!(harness.query_by_label(TOP_Z).is_some(), "the staged height keeps its accessible name");
    assert!(harness.query_by_label(REFUSAL).is_none());
    type_allowance(&mut harness, "0.75");
    harness.get_by_label("Apply").click();
    harness.run();
    harness.state_mut().drain_actions();
    let world = &harness.state().world;
    let entity = camcraft_app::model::find_by_name(world, "Op").expect("operation");
    let op = camcraft_app::model::operation_of(world, &entity).expect("committed operation");
    assert!(matches!(op.params, OpParams::Face { top_z: Some(_), stepdown: Some(_), floor_stock: 0.75, .. }));
}
