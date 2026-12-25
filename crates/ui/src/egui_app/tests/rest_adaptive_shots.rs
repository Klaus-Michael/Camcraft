//! #2884: before/after evidence of the "Rest machining" group on the
//! 2D Adaptive `Passes` tab - the page with the group off and with it
//! on. Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_2884_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the page.
//! Provenance: our own test over the egui_kittest harness; no HSMWorks
//! material involved.

use camcraft_app::machining2d::{RestParams, RestSource};
use crate::egui_app::suites::rest_adaptive_tests::{opened_adaptive, page};

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_2884_SHOTS_OUT"]
fn render_rest_adaptive_evidence_2884() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_2884_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let on = RestParams {
        source: RestSource::PreviousOperations,
        previous_tool_diameter: 0.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    };
    for (name, state) in [("off", opened_adaptive(None)), ("on", opened_adaptive(Some(on)))] {
        let mut h = page(state);
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("adaptive_{name}.png"))).expect("save image");
    }
}