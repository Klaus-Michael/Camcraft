//! #7470, #7472, the property panel: Rotary Flow and Rotary Parallel
//! draw a "Stepdown (radial)" row on their Passes tab, with its hint, and a "Max passes" row once a
//! stepdown is stated; a staged value is not the document's until
//! Apply, Apply commits it as one undoable command, and one undo
//! restores one pass. Asserted structurally per crates/ui/AGENTS.md:
//! labels, roles, painted text. No pixels; the one renderer is the
//! opt-in evidence generator for the PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Point3};
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::dialog_tests::page;

// #8033: a spiral level that dives is a warning (second pre-review).
mod dive;

/// The microARC mill, a laid bar stock, the BN-0600 ball and one seeded
/// `kind` named "Op", its Passes tab open.
fn opened_as(kind: OpType) -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(w, StockShape::Cylinder { diameter: 12.4, height: 32.0 }, loc).expect("stock");
    state.history.execute(w, stock);
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(w, AddTool::new(w, "BN-0600", ball).expect("tool"));
    let op = CreateOperation::new(w, "Op", "BN-0600", SrcRef::Stock, quick_params(kind as usize)).expect("operation");
    state.history.execute(w, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    state
}

fn opened() -> State {
    opened_as(OpType::RotaryFlow)
}

fn stage(state: &mut State, step: Option<f64>, max: Option<u32>) {
    let (OpParams::RotaryFlow { stepdown, max_passes, .. } | OpParams::RotaryParallel { stepdown, max_passes, .. }) = &mut state.op_ui.params
    else {
        panic!("a rotary kind with a stepdown")
    };
    (*stepdown, *max_passes) = (step, max);
}

fn ladder(state: &State) -> (Option<f64>, Option<u32>) {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    match model::operation_of(&state.world, &e).expect("op").params {
        OpParams::RotaryFlow { stepdown, max_passes, .. } | OpParams::RotaryParallel { stepdown, max_passes, .. } => (stepdown, max_passes),
        other => panic!("a rotary kind with a stepdown, got {other:?}"),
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
fn rotary_flow_draws_the_stepdown_row_and_its_cap_once_stated() {
    let mut h = page(opened());
    h.run();
    h.get_by_role_and_label(Role::Label, "Stepdown (radial)");
    assert!(h.query_by_label("Max passes").is_none(), "one pass has no cap to set");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(Role::Label, "Stepdown (radial)").rect().center());
    h.run_steps(2);
    let texts = painted_texts(&h);
    assert!(texts.iter().any(|t| t.contains("no level cuts deeper than the stepdown radially")), "the hint is painted: {texts:?}");
    // #8033: the spiral link styles take a stepdown too, and the hint says how.
    assert!(texts.iter().any(|t| t.contains("a spiral style stays in the cut, one spiral a level")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("where it dives down a wall the ball's side may meet more than one stepdown (a warning on the operation names the level)")), "{texts:?}");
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
    let OpParams::RotaryFlow { max_passes, .. } = &h.state().op_ui.params else { panic!("Rotary Flow") };
    assert_eq!(*max_passes, None, "one pass clears the cap");
}

/// #7470 evidence for the PR body: the Passes tab with no stepdown and
/// with a stepdown and its cap, as `after-<state>.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7470_SHOTS_OUT"]
fn render_rotary_stepdown_evidence_7470() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7470_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for (name, step, max) in [("one-pass", None, None), ("stepdown", Some(1.5), Some(6))] {
        let mut state = opened();
        stage(&mut state, step, max);
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 980.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("after-{name}.png"))).expect("save image");
    }
}

/// The painted hint of the "Stepdown (radial)" row, hovered.
fn stepdown_hint(state: State) -> Vec<String> {
    let mut h = page(state);
    h.run();
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(Role::Label, "Stepdown (radial)").rect().center());
    h.run_steps(2);
    painted_texts(&h)
}

#[test]
fn rotary_parallel_draws_the_stepdown_row_with_its_own_needs() {
    // #7472: Rotary Parallel draws the shared rows; its hint closes with
    // what its own ladder needs, and Flow's keeps its link style.
    let texts = stepdown_hint(opened_as(OpType::RotaryParallel));
    assert!(
        texts.iter().any(|t| t.contains("no level cuts deeper than the stepdown radially") && t.contains("a centre-cutting ball and no radial Top or Bottom")),
        "the hint is painted: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Refused with \"Do not touch\" items, and on a part that is no shape of revolution")),
        "the hint names the two refusals of generate: {texts:?}"
    );
    let texts = stepdown_hint(opened());
    assert!(texts.iter().any(|t| t.ends_with("(a warning on the operation names the level)") && t.contains("The Lift link style lifts over what has no stock")), "Flow's hint keeps its own closing: {texts:?}");
    let mut h = page(opened_as(OpType::RotaryParallel));
    h.run();
    assert!(h.query_by_label("Max passes").is_none(), "one pass has no cap to set");
    let mut state = opened_as(OpType::RotaryParallel);
    stage(&mut state, Some(1.0), None);
    let mut h = page(state);
    h.run();
    h.get_by_role_and_label(Role::Label, "Max passes");
}

#[test]
fn rotary_parallel_applies_and_undoes_the_stepdown_and_keeps_no_lone_cap() {
    let mut state = opened_as(OpType::RotaryParallel);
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
    let mut state = opened_as(OpType::RotaryParallel);
    stage(&mut state, None, Some(4));
    let mut h = page(state);
    h.run();
    let OpParams::RotaryParallel { max_passes, .. } = &h.state().op_ui.params else { panic!("Rotary Parallel") };
    assert_eq!(*max_passes, None, "one pass clears the cap");
}

/// #7472 evidence for the PR body: Rotary Parallel's Passes tab with no
/// stepdown and with a stepdown and its cap, in both themes, as
/// `<tag>-<theme>-<state>.png` (`CAMCRAFT_7472_SHOTS_TAG`, default `after`).
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7472_SHOTS_OUT"]
fn render_rotary_parallel_stepdown_evidence_7472() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7472_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7472_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    use super::super::theme;
    for (look, tokens) in [("dark", theme::Tokens::DARK), ("light", theme::Tokens::LIGHT)] {
        theme::set_current(&tokens);
        for (name, step, max) in [("one-pass", None, None), ("stepdown", Some(1.5), Some(6))] {
            let mut state = opened_as(OpType::RotaryParallel);
            stage(&mut state, step, max);
            let mut h = Harness::builder()
                .with_size(Vec2::new(620.0, 980.0))
                .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &theme::current()), state);
            theme::apply(&h.ctx);
            h.run_steps(4);
            h.render().expect("render").save(out.join(format!("{tag}-{look}-{name}.png"))).expect("save image");
        }
    }
    theme::set_current(&theme::Tokens::DARK);
}
