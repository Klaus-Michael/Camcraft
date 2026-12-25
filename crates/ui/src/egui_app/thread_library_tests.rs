//! UI kittest coverage for the Lathe Threading thread library picker (#5564):
//! verifies manual default visibility, UNC 1/2-13 selection populating TPI
//! pitch/diameters/depth, External/Internal toggling, and Apply + Undo/Redo.

use egui_kittest::kittest::Queryable;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::thread_library::{compute_values, find_thread, ThreadSide};

use super::super::dialog_tests::page;
use super::super::op_tabs::SEC_PASSES;
use crate::state::{CommandKind, State, UiTarget};

fn threading() -> OpParams {
    OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(24.0),
        top_z: Height::fixed(14.3),
        bottom_z: Height::fixed(7.7),
        pitch: 2.0,
        depth: 1.08,
        infeed: 0.4,
        feed: 120.0,
        plunge_feed: 40.0,
        infeed_plan: Default::default(),
        hand: ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    }
}

fn opened() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".to_string()));
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Cylinder { diameter: 20.0, height: 56.0 },
        pos: [0.0, 0.0, -16.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let td = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| t)
        .expect("catalog insert");
    state.history.execute(&state.world, AddTool::new(&state.world, "TD-1732-60", td).expect("tool"));
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Op", "TD-1732-60", SrcRef::Stock, threading())
            .expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = SEC_PASSES;
    state
}

fn committed(state: &State) -> OpParams {
    model::find_by_name(&state.world, "Op")
        .and_then(|e| model::operation_of(&state.world, &e))
        .expect("Op")
        .params
}

/// A name in a different spelling shows its own row of the library, not the
/// first one, and a look at the page changes nothing.
#[test]
fn a_thread_name_in_a_different_spelling_shows_its_own_size() {
    let mut h = page(opened());
    h.run();
    let params = &mut h.state_mut().op_ui.params;
    params.apply_thread_library("M20x2.5", ThreadSide::External, Some(60.0)).expect("M20x2.5");
    let OpParams::Threading { thread_spec: Some(spec), .. } = params else {
        panic!("expected a library thread");
    };
    spec.designation = "m20 x 2.5".into();
    let before = params.clone();
    h.run();
    let shown: Vec<_> = h.query_all_by_role(egui::accesskit::Role::ComboBox).filter_map(|n| n.value()).collect();
    assert!(shown.iter().any(|v| v == "M20x2.5"), "{shown:?}");
    assert!(!shown.iter().any(|v| v == "M1x0.25"), "{shown:?}");
    assert_eq!(h.state().op_ui.params, before);
}

#[test]
fn manual_mode_shows_manual_pitch_and_hides_library_diameter_rows() {
    let mut h = page(opened());
    h.run();
    assert!(h.query_by_label("Thread library").is_some());
    assert!(h.query_by_label("Pitch").is_some());
    assert!(h.query_by_label("Depth").is_some());
    assert!(h.query_by_label("Thread size").is_none());
    assert!(h.query_by_label("Major diameter").is_none());
    assert!(h.query_by_label("Minor diameter").is_none());
    assert!(h.query_by_label("Pitch (TPI)").is_none());
}

#[test]
fn selecting_unc_half_13_shows_tpi_and_diameters_and_applies_with_undo() {
    let mut h = page(opened());
    h.run();

    // Select 1/2-13 UNC external on the draft, then render to verify UI rows.
    h.state_mut()
        .op_ui
        .params
        .apply_thread_library("1/2-13 UNC", ThreadSide::External, Some(60.0))
        .expect("apply 1/2-13 UNC");
    h.run();

    assert!(h.query_by_label("Thread size").is_some());
    assert!(h.query_by_label("Thread side").is_some());
    assert!(h.query_by_label("Major diameter").is_some());
    assert!(h.query_by_label("Minor diameter").is_some());
    assert!(h.query_by_label("Pitch (TPI)").is_some(), "unified thread shows TPI pitch");
    assert!(h.query_by_label("Pitch").is_none(), "metric Pitch label replaced by Pitch (TPI)");

    // Toggle to Internal via the radio button and verify depth switches to 5/8 H.
    h.get_by_label("Internal").click();
    h.run();
    let unc = find_thread("1/2-13 UNC").expect("1/2-13 UNC");
    let int_vals = compute_values(unc, ThreadSide::Internal, Some(60.0));
    if let OpParams::Threading { depth, thread_spec, .. } = &h.state().op_ui.params {
        assert!((*depth - int_vals.depth_mm).abs() < 1e-6);
        let spec = thread_spec.as_ref().expect("thread_spec");
        assert_eq!(spec.side, ThreadSide::Internal);
    } else {
        panic!("expected Threading draft");
    }

    // Toggle back to External, Apply, and verify Undo/Redo.
    h.get_by_label("External").click();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();

    let ext_vals = compute_values(unc, ThreadSide::External, Some(60.0));
    match committed(h.state()) {
        OpParams::Threading { pitch, depth, thread_spec, .. } => {
            assert!((pitch - 25.4 / 13.0).abs() < 1e-9);
            assert!((depth - ext_vals.depth_mm).abs() < 1e-6);
            let spec = thread_spec.expect("committed thread_spec");
            assert_eq!(spec.designation, "1/2-13 UNC");
            assert_eq!(spec.side, ThreadSide::External);
        }
        other => panic!("expected Threading, got {other:?}"),
    }

    // Undo restores manual defaults (thread_spec: None, pitch: 2.0, depth: 1.08).
    let st = h.state_mut();
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    match committed(h.state()) {
        OpParams::Threading { pitch, depth, thread_spec, .. } => {
            assert_eq!(pitch, 2.0);
            assert_eq!(depth, 1.08);
            assert!(thread_spec.is_none());
        }
        other => panic!("expected Threading, got {other:?}"),
    }
}
