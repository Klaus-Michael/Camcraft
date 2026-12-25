//! #7054 S3: evidence of the post's card and its Jobs row, dark and light.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_7054_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the card.
//! Provenance: our own test; no HSMWorks material involved.

use super::super::*;
use super::make_the_seed_postable;
use crate::egui_app::issues_card::CardTab;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7054_SHOTS_OUT"]
fn render_post_job_evidence_7054() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7054_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for (theme, size) in [("dark", (1366.0, 768.0)), ("light", (1366.0, 768.0)), ("dark", (1024.0, 640.0))] {
        let mut h = Harness::builder().with_size(Vec2::new(size.0, size.1)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        make_the_seed_postable(&mut h);
        let (gate, rx) = std::sync::mpsc::channel::<()>();
        let st = &mut h.state_mut().state;
        st.post_jobs.background = true;
        st.post_jobs.before = Some(Box::new(move || { let _ = rx.recv(); }));
        st.pending.push_back(CommandKind::PostProgramFile(std::env::temp_dir().join("bracket.nc")));
        h.run_steps(4);
        let tag = format!("{theme}_{}", size.0);
        h.render().expect("render").save(out.join(format!("{tag}_card.png"))).expect("save image");
        CardTab::Jobs.set_open(&h.ctx);
        super::super::issues_card::open_card(&mut h);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}_jobs.png"))).expect("save image");
        h.state_mut().state.cancel_post();
        drop(gate);
    }
}
