//! #8249 evidence for the PR body: the whole window on the Passes tab of
//! Rotary Flow (nothing set, a lead, a shift, both) and Rotary Guided
//! (nothing set, a shift), dark and light, as `<tag>_<theme>_<case>.png`;
//! where the page has the choice, also with its drop-down open. Run on
//! main for "before" (this file copied there) and here for "after".
//! Opt-in: writes PNGs only when `CAMCRAFT_8249_SHOTS_OUT` names a folder.
//! Paths are absolute so the file builds on main too.
//! Provenance: our own evidence harness; no vendor material.

use crate::egui_app::tests::*;
use camcraft_app::operation::OpParams;

/// The window on `state`'s Passes tab in `theme`.
fn shot(state: State, theme: &str) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state = state;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1000.0)).build_ui_state(frame, sh);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Op".into()));
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_PASSES;
    h
}

fn set(state: &mut State, lead: f64, shift: f64) {
    match &mut state.op_ui.params {
        OpParams::RotaryFlow { lead_deg, lateral_shift, .. } | OpParams::RotaryGuided { lead_deg, lateral_shift, .. } => {
            (*lead_deg, *lateral_shift) = (lead, shift);
        }
        _ => {}
    }
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8249_SHOTS_OUT"]
fn render_off_tip_evidence_8249() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_8249_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_8249_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    type Open = fn() -> State;
    let flow: Open = crate::egui_app::tests::rotary_flow_page::opened_flow;
    let guided: Open = crate::egui_app::tests::rotary_guided_page::opened_guided;
    for theme in ["dark", "light"] {
        for (case, open, lead, shift) in [
            ("flow_off", flow, 0.0, 0.0),
            ("flow_lead", flow, 10.0, 0.0),
            ("flow_shift", flow, 0.0, 1.0),
            ("flow_both", flow, 10.0, 1.0),
            ("guided_off", guided, 0.0, 0.0),
            ("guided_shift", guided, 0.0, 1.0),
        ] {
            let mut state = open();
            set(&mut state, lead, shift);
            let mut h = shot(state, theme);
            set(&mut h.state_mut().state, lead, shift);
            h.run_steps(6);
            h.render().expect("render").save(out.join(format!("{tag}_{theme}_{case}.png"))).expect("save image");
            // The choice's drop-down, open (after only: main has none).
            let combo = h.query_by(|n| {
                n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() == Some("Keep the cut off the tool's tip")
            });
            if let Some(c) = combo {
                c.click();
                h.run_steps(4);
                h.render().expect("render").save(out.join(format!("{tag}_{theme}_{case}_open.png"))).expect("save image");
            }
        }
    }
}
