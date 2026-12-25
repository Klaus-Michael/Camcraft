//! #7195: before/after evidence of the Engrave page's text form. Opt-in:
//! an ignored test that writes PNGs only when `CAMCRAFT_7195_SHOTS_OUT`
//! names a folder.
//! Gate map: evidence only; asserts nothing about the form.
//! Provenance: our own test, after `fold_shots.rs`; no vendor material.

use camcraft_app::operation::OpType;
use egui::accesskit::Role;

use super::*;

fn engrave_page() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 800.0)).build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        dxf_profile::apply_box_stock(st);
        rack(st, &["EM-0400-2FL"]);
    }
    let kind = OpType::Engrave;
    camcraft_app::ribbon::pinned_set(&h.state().state.world, &[kind.ordinal()]);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, kind.info().label).click();
    h.run_steps(4);
    h
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7195_SHOTS_OUT"]
fn render_engrave_text_evidence_7195() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7195_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let mut h = engrave_page();
    h.render().expect("render").save(out.join("engrave-page.png")).expect("save image");
    // After #7195: "New text…" opens the form under the Source row.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Stock")).click();
    h.run_steps(2);
    h.render().expect("render").save(out.join("engrave-source-list.png")).expect("save image");
    h.get_by_role_and_label(Role::Button, super::super::engrave_text::NEW_TEXT).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::TextInput, "Text").click();
    h.run();
    h.get_by_role_and_label(Role::TextInput, "Text").type_text("SN-0471");
    h.run_steps(3);
    h.render().expect("render").save(out.join("engrave-text-form.png")).expect("save image");
    h.get_by_label("Engrave this text").click();
    h.run_steps(4);
    h.render().expect("render").save(out.join("engrave-text-placed.png")).expect("save image");
}
