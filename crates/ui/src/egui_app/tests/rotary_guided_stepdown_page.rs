//! #7471, the property panel: Rotary Guided draws a "Stepdown (radial)"
//! row on its Passes tab, with its own hint (what its ladder needs), and
//! a "Max passes" row once a stepdown is stated; a staged value is not
//! the document's until Apply, Apply commits it as one undoable command,
//! one undo restores one pass, and one pass keeps no cap. Asserted
//! structurally per crates/ui/AGENTS.md: labels, roles, painted text. No
//! pixels; the one renderer is the opt-in evidence generator for the
//! PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Point3};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::Queryable;

use crate::egui_app::test_harness::Harness;
use crate::operations::quick_params;
use crate::state::{CommandKind, State, UiTarget};

use super::super::dialog_tests::page;

/// The microARC mill, a laid bar stock, the BN-0600 ball and one seeded
/// Rotary Guided named "Op", its Passes tab open.
fn opened() -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(w, StockShape::Cylinder { diameter: 12.4, height: 32.0 }, loc).expect("stock");
    state.history.execute(w, stock);
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(w, AddTool::new(w, "BN-0600", ball).expect("tool"));
    let op = CreateOperation::new(w, "Op", "BN-0600", SrcRef::Stock, quick_params(OpType::RotaryGuided as usize)).expect("operation");
    state.history.execute(w, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    state
}

fn stage(state: &mut State, step: Option<f64>, max: Option<u32>) {
    let OpParams::RotaryGuided { stepdown, max_passes, .. } = &mut state.op_ui.params else { panic!("Rotary Guided") };
    (*stepdown, *max_passes) = (step, max);
}

fn ladder(state: &State) -> (Option<f64>, Option<u32>) {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    match model::operation_of(&state.world, &e).expect("op").params {
        OpParams::RotaryGuided { stepdown, max_passes, .. } => (stepdown, max_passes),
        other => panic!("Rotary Guided, got {other:?}"),
    }
}

fn painted_texts(h: &Harness<'static, State>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn rotary_guided_draws_the_stepdown_row_with_its_own_hint_and_its_cap_once_stated() {
    let mut h = page(opened());
    h.run();
    h.get_by_role_and_label(Role::Label, "Stepdown (radial)");
    assert!(h.query_by_label("Max passes").is_none(), "one pass has no cap to set");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(Role::Label, "Stepdown (radial)").rect().center());
    h.run_steps(2);
    let texts = painted_texts(&h);
    let hint = texts.iter().find(|t| t.contains("no level cuts deeper than the stepdown radially"));
    let hint = hint.unwrap_or_else(|| panic!("the hint is painted: {texts:?}"));
    assert!(hint.contains("a centre-cutting ball"), "Guided's own needs close the hint: {hint}");
    assert!(!hint.contains("Lift link style"), "not Rotary Flow's needs: {hint}");
    let mut state = opened();
    stage(&mut state, Some(1.0), None);
    let mut h = page(state);
    h.run();
    h.get_by_role_and_label(Role::Label, "Max passes");
}

#[test]
fn the_stepdown_applies_and_undoes() {
    let mut state = opened();
    stage(&mut state, Some(1.5), Some(4));
    let mut h = page(state);
    h.run();
    assert_eq!(ladder(h.state()), (None, None), "a staged value must not write the document");
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(ladder(h.state()), (Some(1.5), Some(4)), "Apply commits the stepdown and its cap");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply adds one undoable command");
    assert_eq!(ladder(h.state()), (None, None), "one undo restores one pass");
}

#[test]
fn one_pass_keeps_no_cap() {
    // A cap caps the stepdown's levels only: with the stepdown off, the
    // page clears it, so the document never holds a cap that does nothing.
    let mut state = opened();
    stage(&mut state, None, Some(4));
    let mut h = page(state);
    h.run();
    let OpParams::RotaryGuided { max_passes, .. } = &h.state().op_ui.params else { panic!("Rotary Guided") };
    assert_eq!(*max_passes, None, "one pass clears the cap");
}

/// #7471 evidence for the PR body: the Passes tab with no stepdown and
/// with a stepdown and its cap, as `guided-<state>.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7471_SHOTS_OUT"]
fn render_rotary_guided_stepdown_evidence_7471() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7471_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for (name, step, max) in [("one-pass", None, None), ("stepdown", Some(1.5), Some(6))] {
        let mut state = opened();
        stage(&mut state, step, max);
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 1100.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("guided-{name}.png"))).expect("save image");
    }
}
