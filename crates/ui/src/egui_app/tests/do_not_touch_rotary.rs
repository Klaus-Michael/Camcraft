//! #7407: the Geometry tab of Rotary Guided and of Rotary Parallel shows
//! the "Do not touch" group ("Clearance" and "Pick protected") under the
//! Boundary note, as the 2D Chamfer's does, and never the refusal that
//! names the supported kinds. Asserted structurally per
//! crates/ui/AGENTS.md: labels only. The renderer is the opt-in evidence
//! generator for the PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.
//! Gate map (M4.4): covers ui::egui_app::boundary.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::quat_from_axis_angle;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

/// The microARC mill, a round stock laid on X over a block, the BN-0600 ball and one seeded `kind`
/// operation "Op", its Geometry tab open.
fn opened(kind: OpType) -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-10.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    state.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 16.0, height: 20.0 }, loc).expect("stock"));
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(w, AddTool::new(w, "BN-0600", ball).expect("tool"));
    let block = cube(Point3::new(-10.0, -5.0, -5.0), Point3::new(10.0, 5.0, 5.0));
    state.history.execute(w, ImportModel::from_mesh("bar", block));
    let op = CreateOperation::new(w, "Op", "BN-0600", SrcRef::Stock, quick_params(kind as usize)).expect("operation");
    state.history.execute(w, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    assert_eq!(state.op_ui.params.kind(), kind);
    state.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    state
}

#[test]
fn the_rotary_finishes_show_the_do_not_touch_group_on_their_geometry_tab() {
    for kind in [OpType::RotaryGuided, OpType::RotaryParallel] {
        let mut h = crate::egui_app::dialog_tests::page(opened(kind));
        h.run_steps(3);
        assert!(h.query_by_label("Pick protected").is_some(), "{kind}: the protected picks are offered");
        assert!(h.query_by_label("Clearance").is_some(), "{kind}: the clearance row is drawn");
        assert!(h.query_by_label_contains("is supported on").is_none(), "{kind} takes Do not touch");
    }
}

/// #7407 evidence for the PR body: the properties panel on the Geometry
/// tab of each kind, as PNGs named `<tag>-guided.png` and
/// `<tag>-parallel.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7407_SHOTS_OUT"]
fn render_rotary_do_not_touch_evidence_7407() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7407_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7407_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (kind, name) in [(OpType::RotaryGuided, "guided"), (OpType::RotaryParallel, "parallel")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| crate::egui_app::pages::properties(ui, st, &crate::egui_app::theme::current()), opened(kind));
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}
