//! #7414: before/after evidence of the doors to a tool's numbers - the
//! Properties summary, the tool shape window's Profile tab, and the tool
//! library window that "Edit in tool library" opens after the window was
//! left on its Recipes tab; after the fix also the window that the summary's
//! Flute length Edit button opens. Whole 1280x720 frames, dark and light.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_7414_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the doors.
//! Provenance: our own test, after `fold_shots.rs`; no vendor material.

use super::*;

const TOOL: &str = "EM-0600-4FL";

fn shell(theme: &str) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Tool(TOOL.into()));
    h.run_steps(3);
    h
}

fn save(h: &mut Harness<'static, ShellUi>, out: &std::path::Path, name: &str) {
    let img = h.render().expect("render");
    img.save(out.join(name)).expect("save image");
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7414_SHOTS_OUT"]
fn render_tool_numbers_door_evidence_7414() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7414_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        // 1. The Properties summary of the tool.
        let mut h = shell(theme);
        save(&mut h, &out, &format!("properties-{theme}.png"));
        // 2. Edit tool shape, Profile tab (Draw holder).
        crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
        h.run_steps(2);
        h.get_by_label("Profile").click();
        h.run_steps(4);
        save(&mut h, &out, &format!("shape-profile-{theme}.png"));
        // 3. The window was left on Recipes; "Edit in tool library" again.
        let mut h = shell(theme);
        h.get_by_label(crate::egui_app::tool_summary::EDIT_IN_LIBRARY).click();
        h.run_steps(3);
        h.get_by_label(crate::egui_app::tool_library_dialog::recipes_tab::TAB).click();
        h.run_steps(3);
        h.get_by_label(crate::egui_app::tool_summary::EDIT_IN_LIBRARY).click();
        h.run_steps(4);
        save(&mut h, &out, &format!("library-door-{theme}.png"));
        // 4. After #7414: the summary's Flute length Edit button.
        let mut h = shell(theme);
        if let Some(edit) = h.query_by_label("Edit Flute length") {
            edit.click();
            h.run_steps(4);
            save(&mut h, &out, &format!("library-flute-{theme}.png"));
        }
    }
}
