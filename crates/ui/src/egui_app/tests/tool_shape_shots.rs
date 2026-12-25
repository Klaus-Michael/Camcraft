//! #7413: before/after evidence of the tool shape window - the Profile
//! tab (Draw holder and Draw cutter, Custom, the BT30 ER20 library holder)
//! at the window's default size, dark and light, cropped to the window;
//! then the whole 1280 × 720 screen (the tests' size) with a Tool refusal:
//! the window opens above the Issues pill its word points to.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_7413_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the window.
//! Provenance: our own test, after `fold_shots.rs`; no vendor material.

use egui_kittest::kittest::NodeT;

use super::*;

const TOOL: &str = "EM-0600-4FL";

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7413_SHOTS_OUT"]
fn render_tool_shape_evidence_7413() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7413_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for cutter in [false, true] {
            let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
            theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
            h.run_steps(3);
            crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
            h.run_steps(2);
            // The tool holds the BT30 ER20 library holder, as in the report.
            h.state_mut().state.pick_library_holder("BT30 ER20");
            h.state_mut().state.queue_apply_tool_holder();
            h.run_steps(3);
            h.get_by_label("Profile").click();
            h.run_steps(2);
            if cutter {
                h.get_by_label("Draw cutter").click();
                h.run_steps(2);
            }
            h.get_by_label("Custom").click();
            h.run_steps(4);
            let title = format!("Tool shape: {TOOL}");
            let win = h
                .query_all_by_role(egui::accesskit::Role::Window)
                .find(|n| n.accesskit_node().label().as_deref() == Some(title.as_str()))
                .map(|n| n.rect())
                .expect("the shape window");
            let img = h.render().expect("render");
            let r = win.expand(8.0).intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(img.width() as f32, img.height() as f32)));
            let crop = image::imageops::crop_imm(&img, r.min.x as u32, r.min.y as u32, r.width() as u32, r.height() as u32).to_image();
            let what = if cutter { "cutter" } else { "holder" };
            crop.save(out.join(format!("tool-shape-{what}-{theme}.png"))).expect("save image");
        }
        let mut h = shell_harness();
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(3);
        h.state_mut().state.refuse(crate::state::ErrorScope::Tool, "tool not updated: an example refusal".to_owned());
        crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
        h.run_steps(3);
        h.get_by_label("Profile").click();
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("tool-shape-refusal-1280x720-{theme}.png"))).expect("save image");
    }
}
