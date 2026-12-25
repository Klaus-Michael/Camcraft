//! #7409, the property panel: Rotary Parallel, Rotary Flow and Rotary
//! Guided draw a "Stock to leave" row on their Passes tab, with its
//! hint; a value staged in the draft is not the document's until Apply,
//! Apply commits it as one undoable command, and one undo restores 0.
//! Asserted structurally per crates/ui/AGENTS.md: labels, roles,
//! painted text. No pixels; the one renderer is the opt-in evidence
//! generator for the PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Point3};
use camcraft_app::operation::{Height, OpParams, OpType, RadialHeight, RadialSource, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::dialog_tests::page;

const KINDS: [OpType; 3] = [OpType::RotaryParallel, OpType::RotaryFlow, OpType::RotaryGuided];

/// The microARC mill, a laid bar stock, the BN-0600 ball and one seeded
/// op of `kind` named "Op", its Passes tab open.
fn opened(kind: OpType) -> State {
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

fn leave_of(p: &OpParams) -> f64 {
    match p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave,
        other => panic!("a rotary ball kind, got {other:?}"),
    }
}

fn live(state: &State) -> OpParams {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    model::operation_of(&state.world, &e).expect("op").params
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
fn the_rotary_ball_kinds_draw_the_stock_to_leave_row_with_its_hint() {
    for kind in KINDS {
        let mut h = page(opened(kind));
        h.run();
        h.get_by_role_and_label(Role::Label, "Stock to leave");
        h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
        h.hover_at(h.get_by_role_and_label(Role::Label, "Stock to leave").rect().center());
        h.run_steps(2);
        let texts = painted_texts(&h);
        assert!(
            texts.iter().any(|t| t.contains("the ball stays this far off the part along the surface normal")),
            "{kind:?}: the allowance hint is painted; painted: {texts:?}"
        );
    }
}

#[test]
fn the_stock_to_leave_applies_and_undoes() {
    for kind in KINDS {
        let mut state = opened(kind);
        match &mut state.op_ui.params {
            OpParams::RotaryParallel { stock_to_leave, .. }
            | OpParams::RotaryFlow { stock_to_leave, .. }
            | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave = 0.3,
            other => panic!("{other:?}"),
        }
        let mut h = page(state);
        h.run();
        assert_eq!(leave_of(&live(h.state())), 0.0, "{kind:?}: a staged value must not write the document");
        h.get_by_label("Apply").click();
        h.run();
        h.state_mut().drain_actions();
        assert_eq!(leave_of(&live(h.state())), 0.3, "{kind:?}: Apply commits the allowance");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world), "{kind:?}: Apply adds one undoable command");
        assert_eq!(leave_of(&live(h.state())), 0.0, "{kind:?}: one undo restores 0");
    }
}

/// #7409 review: inch entry. With the document in inches, 0.02 typed in
/// the row is 0.508 mm on the document after Apply.
#[test]
fn the_stock_to_leave_takes_inch_entry() {
    use egui::{Key, Modifiers};
    for kind in KINDS {
        let mut state = opened(kind);
        state.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
        state.drain_actions();
        let mut h = page(state);
        h.run();
        let spin = h.get_by_role_and_label(Role::SpinButton, "Stock to leave");
        spin.scroll_to_me();
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "Stock to leave").click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "Stock to leave").type_text("0.02");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        h.get_by_label("Apply").scroll_to_me();
        h.run();
        h.get_by_label("Apply").click();
        h.run();
        h.state_mut().drain_actions();
        let got = leave_of(&live(h.state()));
        assert!((got - 0.508).abs() < 1e-9, "{kind:?}: 0.02 in is 0.508 mm, got {got}");
    }
}

/// #7409 evidence for the PR body: each kind's Passes tab as
/// `<tag>-<kind>.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7409_SHOTS_OUT"]
fn render_rotary_leave_evidence_7409() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7409_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7409_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (kind, name) in [(OpType::RotaryParallel, "parallel"), (OpType::RotaryFlow, "flow"), (OpType::RotaryGuided, "guided")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), opened(kind));
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}

// ---- #8034: evidence for the rotary Heights tab ----

/// The `radial_rows_tests` bar and ball, plus "P1" (Rotary Parallel, Clearance
/// Z 31.2 beside a Clearance radius) and "F1" (Rotary Flow, radius 25 / 20).
fn world_with_both_8034() -> State {
    let mut state = super::super::suites::radial_rows_tests::opened();
    let mut p = quick_params(OpType::RotaryParallel as usize);
    if let OpParams::RotaryParallel { clearance_z, clearance_r, retract_z, .. } = &mut p {
        *clearance_z = Height::fixed(31.2);
        *clearance_r = Some(RadialHeight::of(RadialSource::StockOd, 5.0));
        *retract_z = Some(Height::fixed(40.0));
    }
    let mut below = quick_params(OpType::RotaryParallel as usize);
    if let OpParams::RotaryParallel { clearance_z, clearance_r, .. } = &mut below {
        *clearance_z = Height::fixed(3.0);
        *clearance_r = Some(RadialHeight::of(RadialSource::StockOd, 5.0));
    }
    let mut f = quick_params(OpType::RotaryFlow as usize);
    if let OpParams::RotaryFlow { clearance_z, retract_z, .. } = &mut f {
        *clearance_z = Height::fixed(25.0);
        *retract_z = Some(Height::fixed(20.0));
    }
    for (name, params) in [("P1", p), ("P2", below), ("F1", f)] {
        let op = CreateOperation::new(&state.world, name, "BN-0600", SrcRef::Entity("bar".into()), params).expect("op");
        state.history.execute(&state.world, op);
    }
    state
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8034_SHOTS_OUT"]
fn render_rotary_heights_evidence_8034() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_8034_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8034_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for (op, kind) in [("P1", "parallel"), ("P2", "parallel_below"), ("F1", "flow")] {
            let mut sh = ShellUi::blank();
            sh.state = world_with_both_8034();
            let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1150.0)).build_ui_state(frame, sh);
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
            crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(op.into()));
            h.state_mut().state.op_tab = super::super::op_tabs::SEC_HEIGHTS;
            h.run_steps(6);
            h.render().expect("render").save(out.join(format!("{tag}_{theme}_{kind}.png"))).expect("save image");
        }
    }
}
