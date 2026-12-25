//! #7889: the before and after pictures of the pull request, from the real
//! shell. The same file runs on both heads: it uses nothing of the hover's
//! own code, so the pictures differ only by the change.
//! Provenance: our own evidence generator.

use super::*;

/// The shell on the Simulate tab with a job of four operations, one of them
/// very short.
fn arm(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = armed(size);
    crate::egui_app::panes::select_tab(&mut h.state_mut().state, WorkTab::Simulate);
    let mut sc = job();
    sc.ops[3] = "Drill4".into();
    // An operation of the document: its tool has a change mark (#7968).
    sc.ops[0] = "Contour1".into();
    let st = &mut h.state_mut().state;
    st.sim = Some(Sim { t: 90.0, playing: false, speed: 4.0 });
    st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(sc)));
    h.run_steps(3);
    h
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_EVIDENCE_SCREENSHOTS_OUT"]
fn render_timeline_hover_evidence_7889() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let _g = snapshot_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_EVIDENCE_SCREENSHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_EVIDENCE_SCREENSHOTS_TAG").unwrap_or_else(|_| "after".into());
    std::fs::create_dir_all(&out).expect("the folder");
    for (theme, word) in [(ThemeRef::Dark, "dark"), (ThemeRef::Named("light".to_owned()), "light")] {
        for (size, wide) in [(Vec2::new(1366.0, 768.0), "1366"), (Vec2::new(1000.0, 640.0), "1000")] {
            let mut h = arm(size);
            theme_set(&mut h.state_mut().state.session_prefs, &theme);
            h.run_steps(3);
            tips_at_once(&h.ctx);
            let bar = h.get_by_role_and_label(Role::Slider, SCRUB_NAME).rect();
            for (t, what) in [(150.0, "pocket"), (0.5, "change"), (62.75, "narrow"), (215.0, "last")] {
                h.hover_at(egui::pos2(timeline::x_of(t, 220.2, bar.left(), bar.width()), bar.center().y));
                h.run_steps(4);
                h.render().expect("render").save(out.join(format!("{tag}_{word}_{wide}_{what}.png"))).expect("the PNG");
            }
        }
    }
    theme_set(&mut armed(Vec2::new(1000.0, 640.0)).state_mut().state.session_prefs, &ThemeRef::Dark);
}
