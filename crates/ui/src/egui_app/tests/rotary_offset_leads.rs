//! #7479 slice B, the operation page: Rotary Offset's Lead in / Lead out
//! tab draws the Level end group (Straight lift, Arc) between Entry and
//! Linking, showing the approach's `level_exit_arc`; its help (the arc's
//! fallback, the angles true at each level's radius) rides the hover. Asserted structurally
//! per crates/ui/AGENTS.md - labels and painted text; no pixels. The one
//! renderer is the opt-in evidence generator for the PR's screenshots.
//! Provenance: our own page law; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::dialog_tests::page;

/// A stock, a part, the BN-0600 ball and one Rotary Offset "Op", its
/// Lead in / Lead out tab open, the entry and level end as given.
fn opened(entry: Entry3D, arc: bool) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
    state.drain_actions();
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(&state.world, AddTool::new(&state.world, "BN-0600", ball).expect("tool"));
    state.history.execute(&state.world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let op = CreateOperation::new(&state.world, "Op", "BN-0600", SrcRef::Stock, quick_params(OpType::RotaryOffset as usize)).expect("operation");
    state.history.execute(&state.world, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    if let OpParams::RotaryOffset { entry: e, links, .. } = &mut state.op_ui.params {
        *e = entry;
        links.approach.level_exit_arc = arc;
    }
    state.op_tab = super::super::op_tabs::SEC_LEADS;
    state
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
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

#[test]
fn the_level_end_group_shows_the_lift() {
    let mut h = page(opened(Entry3D::Helix, false));
    h.run();
    h.get_by_role_and_label(Role::Label, "Lead-out");
    let texts = painted_texts(&h);
    // The group sits between Entry and Linking, with the lift chosen.
    let at = |t: &str| texts.iter().position(|x| x == t).unwrap_or_else(|| panic!("{t} not painted: {texts:?}"));
    assert!(at("ENTRY") < at("LEVEL END") && at("LEVEL END") < at("LINKING"), "{texts:?}");
    assert!(at("LEVEL END") < at("Straight lift"), "{texts:?}");
}

#[test]
fn the_arc_is_chosen_on_the_same_row() {
    let mut h = page(opened(Entry3D::Ramp, true));
    h.run();
    let texts = painted_texts(&h);
    let end = texts.iter().position(|x| x == "LEVEL END").expect("group");
    assert_eq!(texts.get(end + 2).map(String::as_str), Some("Arc"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "zig-zag at the level-to-level ramp angle"), "an unset angle is not one chord here: {texts:?}");
}

#[test]
fn the_lead_out_row_says_where_the_angles_are_true() {
    // The help rides the hover of the Lead-out row.
    let mut h = page(opened(Entry3D::Ramp, true));
    h.run();
    h.get_by_role_and_label(Role::Label, "Lead-out").hover();
    h.run_steps(30);
    assert!(h.query_by_label_contains("true at the tool tip on each level's radius").is_some(), "the tip, not the ball centre");
    assert!(h.query_by_label_contains("with the Plunge entry nothing is mapped").is_some(), "the Keep down ring ramp is named");
}

#[test]
fn another_ladder_has_no_level_end_group() {
    let mut state = opened(Entry3D::Plunge, false);
    state.op_ui.params = quick_params(OpType::Pocket3D as usize);
    let mut h = page(state);
    h.run();
    let texts = painted_texts(&h);
    assert!(texts.iter().any(|t| t == "ENTRY"), "the Lead in / Lead out tab drew: {texts:?}");
    assert!(!texts.iter().any(|t| t == "LEVEL END"), "{texts:?}");
}

/// #7479 evidence for the PR body: the Lead in / Lead out tab with Helix
/// and the straight lift, and with Ramp and the arc, as PNGs named
/// `<tag>-lift.png` and `<tag>-arc.png`; `<tag>-hints.png` is the arc's
/// with the Lead-out row hovered, its help shown.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7479_SHOTS_OUT"]
fn render_rotary_offset_leads_evidence_7479() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7479_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7479_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (state, name) in [(opened(Entry3D::Helix, false), "lift"), (opened(Entry3D::Ramp, true), "arc")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 1100.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
        if name == "arc" {
            h.get_by_role_and_label(Role::Label, "Lead-out").hover();
            h.run_steps(30);
            h.render().expect("render").save(out.join(format!("{tag}-hints.png"))).expect("save image");
        }
    }
}
