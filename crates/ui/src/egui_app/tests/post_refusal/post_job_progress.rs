//! #7054 S5 in the shell: the post's card says the real stage of the check
//! and its meter, and Cancel stops the worker, not only its answer.
//! Gate map: covers ui::post_job, ui::post_job::hold,
//! ui::egui_app::view_notices::post_card.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use camcraft_app::posting::job::Stage;

use super::super::structural::painted;
use super::super::*;
use super::make_the_seed_postable;
use crate::egui_app::view_notices::post_card::CANCEL_POST;
use crate::post_job::CANCELLED;

type Shell = Harness<'static, ShellUi>;

/// The seed posts on a worker that is held at its start.
fn held(size: (f32, f32), theme: &str) -> (Shell, Sender<()>) {
    let mut h = Harness::builder().with_size(Vec2::new(size.0, size.1)).build_ui_state(frame, ShellUi::seeded());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
    make_the_seed_postable(&mut h);
    let (gate, rx) = mpsc::channel::<()>();
    let st = &mut h.state_mut().state;
    st.post_jobs.background = true;
    st.post_jobs.before = Some(Box::new(move || { let _ = rx.recv(); }));
    st.pending.push_back(CommandKind::PostProgramFile(std::env::temp_dir().join("bracket.nc")));
    h.run_steps(4);
    assert!(h.state().state.post_jobs.busy(), "{}", *h.state().state.status);
    (h, gate)
}

fn has(h: &Shell, words: &str) -> bool {
    painted(h).iter().any(|(t, _)| t == words)
}

fn meter(h: &Shell) -> Option<String> {
    let mut all = h.query_all_by_role(egui::accesskit::Role::ProgressIndicator);
    all.next().and_then(|n| egui_kittest::kittest::NodeT::accesskit_node(&n).label())
}

#[test]
fn the_card_says_the_stage_and_its_meter() {
    let (mut h, gate) = held((1366.0, 768.0), "dark");
    let watch = h.state().state.post_jobs.watch().expect("a check runs");
    for (stage, words, percent) in [
        (Stage::Copying, "copying the document", "0%"),
        (Stage::Streams, "building streams", "2%"),
        (Stage::Stock { at: 3, of: 12 }, "checking stock, operation 3 of 12", "8%"),
        (Stage::Mount { at: 1, of: 1 }, "running post", "20%"),
        (Stage::Mount { at: 2, of: 3 }, "running post, mount 2 of 3", "45%"),
        (Stage::File { at: 2, of: 3 }, "running post, operation 2 of 3", "45%"),
        (Stage::Checked, "checks passed", "97%"),
        (Stage::Writing, "writing", "99%"),
    ] {
        watch.enter(stage).expect("not stopped");
        h.run_steps(2);
        assert!(has(&h, "Posting bracket.nc") && has(&h, words), "{words}: {:?}", painted(&h));
        assert_eq!(meter(&h).as_deref(), Some(percent), "{words}");
    }
    h.state_mut().state.cancel_post();
    drop(gate);
}

/// The narrowest card holds its three lines and its Cancel.
#[test]
fn a_small_window_shows_the_stage_and_cancel() {
    let (mut h, gate) = held((1024.0, 640.0), "dark");
    let watch = h.state().state.post_jobs.watch().expect("a check runs");
    watch.enter(Stage::Stock { at: 13, of: 24 }).expect("not stopped");
    h.run_steps(2);
    assert!(has(&h, "checking stock, operation 13 of 24"), "{:?}", painted(&h));
    let cancel = h.get_by_label(CANCEL_POST).rect();
    assert!(h.ctx.content_rect().contains_rect(cancel), "{cancel:?}");
    h.state_mut().state.cancel_post();
    drop(gate);
}

/// Cancel tells the worker, and the worker ends at its next stop point:
/// it never comes to the copy's streams.
#[test]
fn cancel_stops_the_worker_itself() {
    let (mut h, gate) = held((1366.0, 768.0), "dark");
    let watch = h.state().state.post_jobs.watch().expect("a check runs");
    h.get_by_label(CANCEL_POST).click();
    h.run_steps(2);
    assert_eq!(h.state().state.status, CANCELLED);
    // The worker has not ended: the card says so, and offers no Cancel.
    assert!(has(&h, "Posting bracket.nc") && has(&h, "stopping - nothing is written"), "{:?}", painted(&h));
    assert!(h.query_by_label(CANCEL_POST).is_none());
    assert!(crate::egui_app::view_pass::state_redraw_delay(&h.state().state, Duration::MAX, false).is_some_and(|d| d < Duration::from_secs(1)), "it is polled");
    drop(gate);
    while h.state().state.post_progress().is_some() {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(h.state_mut().state.finish_post_frame(), "its end asks for one more frame");
    h.run_steps(1);
    assert!(!has(&h, "Posting bracket.nc"), "the card goes with the worker");
    assert_eq!(watch.reading().stage, Stage::Copying, "the worker went on after Cancel");
}

/// The document moved after the check: the post is refused, and it never
/// said "writing".
#[test]
fn a_stale_post_never_says_writing() {
    let (mut h, gate) = held((1366.0, 768.0), "dark");
    let watch = h.state().state.post_jobs.watch().expect("a check runs");
    drop(gate);
    h.state().state.post_jobs.wait_checked();
    assert_eq!(watch.reading().stage, Stage::Checked);
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    assert!(h.state().state.status.starts_with("post not written"), "{}", *h.state().state.status);
    assert_eq!(watch.reading().stage, Stage::Checked);
}

/// A dropped hold ends early too, so it holds up no later one.
#[test]
fn a_dropped_hold_stops_its_worker() {
    let mut h = shell_harness();
    make_the_seed_postable(&mut h);
    let (gate, rx) = mpsc::channel::<()>();
    let st = &mut h.state_mut().state;
    st.post_jobs.background = true;
    st.post_jobs.hold.debounce = Duration::ZERO;
    st.post_jobs.hold.before = Some(Box::new(move || { let _ = rx.recv(); }));
    st.pending.push_back(CommandKind::PostProgramDialog);
    let mut watch = None;
    for _ in 0..3000 {
        h.run_steps(1);
        watch = h.state().state.post_jobs.hold.watch();
        if watch.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let watch = watch.expect("a hold runs");
    assert!(!watch.stopped());
    h.state_mut().state.post_jobs.stop();
    assert!(watch.stopped());
    drop(gate);
}

/// Evidence: the card and the Jobs row at three stages. Opt-in.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7054_S5_SHOTS_OUT"]
fn render_post_progress_evidence_7054_s5() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7054_S5_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for (theme, size) in [("dark", (1366.0, 768.0)), ("light", (1366.0, 768.0)), ("dark", (1024.0, 640.0))] {
        let (mut h, gate) = held(size, theme);
        let watch = h.state().state.post_jobs.watch().expect("a check runs");
        for (tag, stage, records) in [
            ("1_stock", Stage::Stock { at: 3, of: 12 }, 0),
            ("2_post", Stage::Mount { at: 2, of: 3 }, 700),
            ("3_checked", Stage::Checked, 0),
        ] {
            watch.enter(stage).expect("not stopped");
            watch.count(records, 1000);
            h.run_steps(3);
            h.render().expect("render").save(out.join(format!("{theme}_{}_{tag}.png", size.0))).expect("save image");
        }
        crate::egui_app::issues_card::CardTab::Jobs.set_open(&h.ctx);
        super::super::issues_card::open_card(&mut h);
        watch.enter(Stage::Stock { at: 3, of: 12 }).expect("not stopped");
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{theme}_{}_jobs.png", size.0))).expect("save image");
        h.state_mut().state.cancel_post();
        h.run_steps(3);
        h.render().expect("render").save(out.join(format!("{theme}_{}_4_stopping.png", size.0))).expect("save image");
        drop(gate);
    }
}
