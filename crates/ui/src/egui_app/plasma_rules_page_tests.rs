//! #5055: the plasma path rules and action points on the Plasma Profile
//! page - the corner, cut end, lead-in and small-hole rows and the action
//! point list. The rows edit the page draft, and Apply rides
//! `EditOperationParams`: a rule set through the page undoes in one step.
//! Provenance: our own tests over our own page.

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::plasma::{ActionPoint, CornerRule, PathRules};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use super::dialog_tests::page;
use crate::state::{CommandKind, State, UiTarget};

/// A plasma op named "Op" (a torch tool, default parameters), opened on
/// the given tab of the operation page.
fn opened(tab: usize) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 1300PL".into()));
    state.drain_actions();
    let tool = camcraft_app::tools::torch_tool(1.5);
    state.history.execute(&state.world, AddTool::new(&state.world, "PT-KERF-150", tool).expect("tool"));
    let params = crate::operations::quick_params(OpType::PlasmaProfile.ordinal());
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Op", "PT-KERF-150", SrcRef::Stock, params).expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = tab;
    state
}

fn rules(state: &State) -> PathRules {
    match model::find_by_name(&state.world, "Op").and_then(|e| model::operation_of(&state.world, &e)).map(|o| o.params) {
        Some(OpParams::PlasmaProfile(p)) => p.rules,
        other => panic!("a plasma op expected, got {other:?}"),
    }
}

fn press(h: &mut Harness<'static, State>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn undo(h: &mut Harness<'static, State>) {
    let st = h.state_mut();
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
}

#[test]
fn a_corner_rule_set_through_the_page_applies_and_undo_removes_it() {
    let mut h = page(opened(super::op_tabs::SEC_PASSES));
    h.run();
    assert!(h.query_by_label("Corner under angle").is_none(), "no corner rows while the rule is off");
    press(&mut h, "Corner rule");
    for label in ["Corner under angle", "Corner feed", "Corner before", "Corner after", "Corner THC lock"] {
        assert!(h.query_by_label(label).is_some(), "the corner rule shows {label:?}");
    }
    assert_eq!(rules(h.state()), PathRules::default(), "the world waits for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    let want = CornerRule { angle: 90.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None };
    assert_eq!(rules(h.state()).corner, Some(want), "Apply committed the rule: {}", h.state().status);
    undo(&mut h);
    assert_eq!(rules(h.state()), PathRules::default(), "one undo removes the rule");
}

#[test]
fn the_page_shows_the_rule_rows_and_the_lead_in_rule_on_its_own_tab() {
    let mut h = page(opened(super::op_tabs::SEC_PASSES));
    h.run();
    for label in ["Lock THC on small holes", "Corner rule", "Cut end rule", "Add action point"] {
        assert!(h.query_by_label(label).is_some(), "Passes has {label:?}");
    }
    let mut h = page(opened(super::op_tabs::SEC_LEADS));
    h.run();
    assert!(h.query_by_label("Lead-in rule").is_some(), "the leads tab has the lead-in rule");
    press(&mut h, "Lead-in rule");
    assert!(h.query_by_label("Lead-in feed").is_some() && h.query_by_label("Lead-in THC lock").is_some());
}

#[test]
fn an_action_point_is_added_applied_and_removed_by_the_page() {
    let mut h = page(opened(super::op_tabs::SEC_PASSES));
    h.run();
    press(&mut h, "Add action point");
    press(&mut h, "Remove action point 1");
    assert!(h.query_by_label("Action point 1 X").is_none(), "the remove button drops the row");
    press(&mut h, "Add action point");
    for label in ["Action point 1 X", "Action point 1 Y", "Action point 1 length", "Action point 1 feed", "Action point 1 THC lock", "Action point 1 signal"] {
        assert!(h.query_by_label(label).is_some(), "the point shows {label:?}");
    }
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    let want = ActionPoint { at: camcraft_app::geo2d::Point2::new(0.0, 0.0), length: 10.0, feed: 1.0, thc_lock: true, signal: None };
    assert_eq!(rules(h.state()).actions, vec![want], "Apply committed the point: {}", h.state().status);
    undo(&mut h);
    assert!(rules(h.state()).actions.is_empty(), "undo removes the point");
}

#[test]
fn the_corner_dwell_row_sets_the_dwell_through_apply_and_undo() {
    // #5053: the dwell row lives under the corner rule, off by default.
    let mut h = page(opened(super::op_tabs::SEC_PASSES));
    h.run();
    assert!(h.query_by_label("Corner dwell").is_none(), "no dwell row while the corner rule is off");
    press(&mut h, "Corner rule");
    assert!(h.query_by_label("Corner dwell time").is_none(), "the dwell is off by default");
    press(&mut h, "Corner dwell");
    assert!(h.query_by_label("Corner dwell time").is_some(), "the dwell shows its time row");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(rules(h.state()).corner.and_then(|c| c.dwell), Some(0.25), "Apply committed the dwell: {}", h.state().status);
    undo(&mut h);
    assert_eq!(rules(h.state()), PathRules::default(), "one undo removes the rule and its dwell");
}
