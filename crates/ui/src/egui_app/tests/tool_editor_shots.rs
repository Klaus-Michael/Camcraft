//! #5447: before/after evidence of the tool library editor - the Details
//! tab of the seeded document's first tool, through the real render path.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_5447_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the editor.
//! Provenance: our own test, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.
//!
//! The steps use labels and APIs that the old and the new editor share, so
//! the same test renders the before shot on main and the after shot on this
//! branch's head; the pixels differ only by the code under review.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5447_SHOTS_OUT"]
fn render_tool_editor_evidence_5447() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_5447_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let size = egui::vec2(1280.0, 900.0);
    let mut h = Harness::builder().with_size(size).build_ui_state(super::frame, ShellUi::seeded());
    h.run_steps(3);
    let Some(name) = h.state().state.tool_names().first().cloned() else {
        eprintln!("tool_editor_5447: the seeded document has no tool - skipped");
        return;
    };
    // The ribbon's Tools cell opens the window, the seeded tool opens in
    // its editor, and the Details tab shows the catalog group (#898) with
    // the maximum ramp angle row (#5447) on this branch.
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(2);
    h.state_mut().state.open_tool_in_library(&name);
    h.run_steps(3);
    let win = h
        .query_all_by_role(Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool library"))
        .unwrap_or_else(|| panic!("the Tool library window is not open"));
    win.get_by_role_and_label(Role::Button, "Details").click();
    h.run_steps(4);
    h.render().expect("render").save(out.join("tool_editor_5447.png")).expect("save image");
}