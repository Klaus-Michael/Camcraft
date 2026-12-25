//! #5319: the viewport's tab pick on a Plasma Profile with automatic
//! tabs. The marks draw where the generator lays the tabs, only while
//! the profile's page shows; an armed click on an automatic tab's mark
//! suppresses that tab as one undo step (the document turns dirty), a
//! click on the outline's edge away from the tabs places a manual tab,
//! and a click while the page holds unapplied edits is refused by name.
//! Provenance: our own tests over our own pick; no vendor material.

use super::*;
use camcraft_app::commands::{CreateOperation, ImportModel};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::operation::{Height, JetTabsOp, OpType, SrcRef};
use camcraft_app::waterjet::AutoTabs;

use crate::state::CommandKind;

const TORCH: &str = "PT-KERF-150";

/// A 40 x 40 x 5 plate on a plasma table, cut by Plasma1 with four
/// automatic tabs; its page open on the Passes tab, the camera looking
/// down on it.
fn job() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 1300PL".into()));
    state.pending.push_back(CommandKind::AddTool { name: TORCH.into(), tool: camcraft_app::tools::torch_tool(1.5) });
    state.drain_actions();
    state.history.execute(&state.world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 5.0))));
    let mut params = crate::operations::quick_params(OpType::PlasmaProfile.ordinal());
    if let OpParams::PlasmaProfile(op) = &mut params {
        op.clearance_z = Height::fixed(25.0);
        op.top_z = Height::fixed(5.0);
        op.bottom_z = Height::fixed(0.0);
        op.lead_in = 4.0;
        op.lead_out = 3.0;
        op.tabs = Some(JetTabsOp { width: 2.0, auto: Some(AutoTabs::Count(4)), ..JetTabsOp::default() });
    }
    let cmd = CreateOperation::new(&state.world, "Plasma1", TORCH, SrcRef::Entity("plate".into()), params).expect("create");
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
    state.ui_target = UiTarget::Operation("Plasma1".into());
    state.sync_ops_ui();
    state.op_tab = SEC_PASSES;
    state.op_groups.show_only(state.op_ui.params.kind(), state.op_tab);
    state.properties_shown = true;
    state.panels_open.properties = true;
    state.viewport_rect = ([0.0, 0.0], [800.0, 600.0]);
    state.cam = crate::viewport::Camera::frame([0.0, 0.0, 5.0], 30.0).oriented(0.0, 1.5);
    state
}

fn stored(st: &State) -> JetTabsOp {
    let op = model::find_by_name(&st.world, "Plasma1").and_then(|e| model::operation_of(&st.world, &e)).expect("Plasma1");
    match op.params {
        OpParams::PlasmaProfile(p) => p.tabs.expect("tabs on"),
        _ => panic!("a plasma profile"),
    }
}

/// The logical-px point of world `p` in the viewport.
fn pixel(st: &State, p: [f64; 3]) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let (w, h) = (x1 - x0, y1 - y0);
    let uv = project_uv(&st.cam.mvp(f64::from(w / h)), p).expect("in front of the camera");
    assert!(uv.iter().all(|c| (0.05..0.95).contains(c)), "{p:?} is in view: {uv:?}");
    [x0 + uv[0] * w, y0 + uv[1] * h]
}

#[test]
fn an_armed_click_on_an_automatic_tab_suppresses_it_in_one_undo_step_and_a_click_on_the_edge_places_a_manual_tab() {
    let mut st = job();
    let view = view(&st).expect("a sheet profile is open").expect("the tabs lie");
    let autos: Vec<_> = view.marks.iter().filter(|m| m.auto).copied().collect();
    assert_eq!(autos.len(), 4, "{view:?}");
    arm(&mut st);
    assert!(collecting(&st), "the Passes tab collects the click: {}", st.status);
    assert!(crate::op_picks::collecting(&st));
    let target = autos[0];
    let version = st.doc_version;
    let px = pixel(&st, [target.at.x, target.at.y, view.z]);
    click(&mut st, px);
    st.drain_actions();
    let t = stored(&st);
    assert_eq!(t.suppress.len(), 1, "{}", st.status);
    assert!((t.suppress[0][0] - target.at.x).hypot(t.suppress[0][1] - target.at.y) < 1e-9, "the tab's own gap middle: {:?}", t.suppress);
    assert!(st.history.is_dirty(), "a landed pick dirties the document");
    assert!(st.doc_version > version, "the document version moves, as Apply moves it");
    assert!(st.status.contains("suppressed"), "{}", st.status);
    st.sync_ops_ui();
    assert!(collecting(&st), "the pick stays armed for the next tab");
    st.history.undo(&st.world);
    st.doc_version += 1;
    st.sync_ops_ui();
    assert!(stored(&st).suppress.is_empty(), "one undo step brings the tab back");
    // The outline's right edge, clear of its mid-edge tab and the corners.
    let px = pixel(&st, [20.0, 10.0, view.z]);
    click(&mut st, px);
    st.drain_actions();
    let t = stored(&st);
    assert_eq!((t.count, t.at.len()), (1, 1), "{}", st.status);
    assert!((t.at[0][0] - 20.0).abs() < 0.5 && (t.at[0][1] - 10.0).abs() < 0.5, "{:?}", t.at);
    // Unapplied edits refuse the pick and change nothing.
    st.sync_ops_ui();
    if let OpParams::PlasmaProfile(op) = &mut st.op_ui.params {
        op.lead_in = 5.0;
    }
    let before = stored(&st);
    let px = pixel(&st, [20.0, -10.0, view.z]);
    click(&mut st, px);
    st.drain_actions();
    assert_eq!(stored(&st), before);
    assert!(st.status.contains("not applied"), "{}", st.status);
}

#[test]
fn marks_draw_for_the_open_sheet_profile_and_hide_elsewhere() {
    let mut st = job();
    let (manual, auto) = marks(&st, 800.0 / 600.0);
    assert!(manual.is_empty(), "no manual tab yet");
    assert_eq!(auto.len(), 16, "a 4-segment square for each of the four automatic tabs");
    st.properties_shown = false;
    assert_eq!(marks(&st, 1.3), (Vec::new(), Vec::new()), "the marks hide with the properties pane");
    st.properties_shown = true;
    st.op_ui.params = crate::operations::quick_params(OpType::Pocket.ordinal());
    assert_eq!(marks(&st, 1.3), (Vec::new(), Vec::new()), "no marks on a kind without tabs");
}
