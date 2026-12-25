//! #6762 part 1b, the property panel: Rotary Flow's Lead in / Lead
//! out tab. The kind shows the tab; on it the "Tangential lead" group
//! arms with its checkbox (seeding a 2 mm radius), shows its Radius row,
//! applies as one command and undoes; off is the radial plunge and lift.
//! Asserted structurally per crates/ui/AGENTS.md: labels, roles. No
//! pixels; the one renderer is the opt-in evidence generator for the
//! PR's screenshots.
//! Provenance: our own page law; no vendor material.

use super::*;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{OpParams, OpType};
use egui::accesskit::Role;

use super::super::dialog_tests::page;
use super::super::op_tabs::{SEC_LEADS, has_section};
use super::rotary_flow_page::opened_flow;

fn lead_of(params: &OpParams) -> RotaryLead {
    match params {
        OpParams::RotaryFlow { pass_lead, .. } => *pass_lead,
        _ => panic!("not a Rotary Flow"),
    }
}

fn live(state: &State) -> OpParams {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    model::operation_of(&state.world, &e).expect("op").params
}

fn on_leads() -> State {
    let mut state = opened_flow();
    state.op_tab = SEC_LEADS;
    state
}

#[test]
fn rotary_flow_has_the_lead_in_lead_out_tab() {
    assert!(has_section(OpType::RotaryFlow, SEC_LEADS), "the kind shows the Lead in / Lead out tab");
    let mut h = page(on_leads());
    h.run();
    h.get_by_role_and_label(Role::Label, "Tangential lead");
    assert!(h.query_by_label("Radius").is_none(), "the seed's lead is off: no radius row");
}

#[test]
fn the_tangential_lead_arms_applies_and_undoes() {
    let mut h = page(on_leads());
    h.run();
    assert_eq!(lead_of(&h.state().op_ui.params), RotaryLead::None, "the seed has no lead");
    let row = h.get_by_role_and_label(Role::Label, "Tangential lead").rect();
    let toggle = h
        .query_all_by(|n| n.role() == Role::CheckBox)
        .find(|n| (n.rect().center().y - row.center().y).abs() < row.height())
        .expect("the lead group's checkbox");
    toggle.click();
    h.run_steps(2);
    assert_eq!(lead_of(&h.state().op_ui.params), RotaryLead::Tangential { radius: 2.0 }, "arming seeds 2 mm");
    h.get_by_role_and_label(Role::Label, "Radius");
    assert_eq!(lead_of(&live(h.state())), RotaryLead::None, "a staged arm must not write the document");
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(lead_of(&live(h.state())), RotaryLead::Tangential { radius: 2.0 }, "Apply commits the lead");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply adds one undoable command");
    assert_eq!(lead_of(&live(h.state())), RotaryLead::None, "one undo turns the lead off");
}

/// Evidence for the PR body: the properties panel on the Passes tab
/// (the tab strip) and on the Lead in / Lead out tab with the lead
/// armed, as `<tag>-passes.png` and `<tag>-leads.png`. "Before" is the
/// generator run with the Rotary Flow arm of `has_section` taken out
/// (`before-passes.png`: no lead tab).
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6762_FLOW_SHOTS_OUT"]
fn render_rotary_flow_lead_evidence_6762() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6762_FLOW_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6762_FLOW_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    let mut armed = on_leads();
    if let OpParams::RotaryFlow { pass_lead, .. } = &mut armed.op_ui.params {
        *pass_lead = RotaryLead::Tangential { radius: 2.0 };
    }
    for (state, name) in [(opened_flow(), "passes"), (armed, "leads")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}
