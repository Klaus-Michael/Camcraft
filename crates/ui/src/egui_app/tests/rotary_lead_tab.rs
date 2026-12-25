//! #7479 slice A, the operation page: the rotary twins' Lead in / Lead
//! out tab - the "Lead in/out" kind row, and the "Lead arc radius" row
//! once the lead is Tangential - asserted structurally per
//! crates/ui/AGENTS.md (labels, no pixels). The ignored generator below
//! renders the PR's evidence PNGs; the release PNGs stay unchanged.
//! Provenance: our own page law; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;

use super::super::dialog_tests::page;
use super::super::op_tabs::{has_section, SEC_LEADS};

/// Stock, part, the rotary ball (BN-0600), one operation "Op" of `kind`,
/// open on its Lead in / Lead out tab.
fn on_leads(kind: OpType) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let ball = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .map(|(_, t)| t)
        .expect("the catalog's ball-nose entry");
    state.history.execute(&state.world, AddTool::new(&state.world, "BN-0600", ball).expect("tool"));
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Op", "BN-0600", SrcRef::Stock, quick_params(kind as usize)).expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = SEC_LEADS;
    state
}

fn set_lead(state: &mut State, lead: RotaryLead) {
    match &mut state.op_ui.params {
        OpParams::RotaryContour { pass_lead, .. } | OpParams::RotaryParallel { pass_lead, .. } => *pass_lead = lead,
        other => panic!("a rotary twin expected, got {other:?}"),
    }
}

#[test]
fn the_rotary_twins_have_a_lead_tab() {
    assert!(has_section(OpType::RotaryContour, SEC_LEADS));
    assert!(has_section(OpType::RotaryParallel, SEC_LEADS));
}

#[test]
fn the_lead_tab_shows_the_kind_then_the_radius_when_tangential() {
    for kind in [OpType::RotaryContour, OpType::RotaryParallel] {
        // Off, the default: the kind row alone.
        let mut h = page(on_leads(kind));
        h.run();
        assert!(h.query_by_label("Lead in/out").is_some(), "{kind:?}: the kind row is drawn");
        assert!(h.query_by_label("Lead arc radius").is_none(), "{kind:?}: no radius while off");
        // Tangential: the radius row joins it.
        let mut state = on_leads(kind);
        set_lead(&mut state, RotaryLead::Tangential { radius: 2.0 });
        let mut h = page(state);
        h.run();
        assert!(h.query_by_label("Lead in/out").is_some(), "{kind:?}");
        assert!(h.query_by_label("Lead arc radius").is_some(), "{kind:?}: the radius row is drawn");
    }
}

/// #7479 evidence for the PR body: the properties panel on the Lead in
/// / Lead out tab of each twin with a Tangential lead, as PNGs named
/// `<tag>-<kind>-leads.png`.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7479_SHOTS_OUT"]
fn render_rotary_lead_tab_evidence_7479() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7479_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7479_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (kind, name) in [(OpType::RotaryContour, "rotary-contour"), (OpType::RotaryParallel, "rotary-parallel")] {
        let mut state = on_leads(kind);
        set_lead(&mut state, RotaryLead::Tangential { radius: 2.0 });
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}-leads.png"))).expect("save image");
    }
}
