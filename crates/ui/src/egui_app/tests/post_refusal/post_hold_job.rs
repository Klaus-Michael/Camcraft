//! #7054 S4 in the shell: the Post dialog's hold runs on the post job, after
//! the document and the dialog stand still. A frame runs no post; until the
//! hold answers the line says "checking", which is never a pass and shows
//! no Ready and no reason row; an answer about an older document is
//! dropped; a press of Post drops the hold. A worker is held at its start
//! by a channel, so no frame races it.
//! Gate map: covers ui::post_job::hold, ui::egui_app::post_dialog_tabs::post_verdict.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use super::super::structural::painted;
use super::super::*;
use super::make_the_seed_postable;
use crate::egui_app::issues_card::rows;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::post_verdict::Verdict;

#[path = "post_hold_job/before_the_answer.rs"]
mod before_the_answer;
#[path = "post_hold_job/reopen.rs"]
mod reopen;

type Shell = Harness<'static, ShellUi>;

const LONG: Duration = Duration::from_secs(3600);

/// The seed with a contour that posts, background posting on, no wait.
fn postable() -> Shell {
    let mut h = shell_harness();
    make_the_seed_postable(&mut h);
    background(&mut h, Duration::ZERO);
    h
}

fn background(h: &mut Shell, debounce: Duration) {
    let st = &mut h.state_mut().state;
    st.post_jobs.background = true;
    st.post_jobs.hold.debounce = debounce;
}

fn open(h: &mut Shell) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(3);
}

fn tab(h: &mut Shell, tab: PostDialogTab) {
    h.state_mut().state.post_dialog.as_mut().expect("the dialog is open").tab = tab;
    h.run_steps(3);
}

fn texts(h: &Shell) -> Vec<String> {
    painted(h).into_iter().map(|(t, _)| t).collect()
}

fn line(h: &Shell) -> String {
    texts(h).into_iter().find(|t| t.starts_with("Verification:")).unwrap_or_default()
}

fn has(h: &Shell, t: &str) -> bool {
    texts(h).iter().any(|x| x == t)
}

fn starts(h: &Shell) -> usize {
    h.state().state.post_jobs.hold.starts
}

fn in_window(h: &Shell) -> usize {
    h.state().state.post_jobs.hold.in_window
}

/// Frames until no hold waits or runs.
fn settle_hold(h: &mut Shell) {
    for _ in 0..3000 {
        h.run_steps(1);
        if !h.state().state.post_jobs.hold.busy() {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("the hold did not end: {}", line(h));
}

/// Frames until the worker has started (it is held by the gate).
fn until_running(h: &mut Shell) {
    for _ in 0..3000 {
        h.run_steps(1);
        if h.state().state.post_jobs.hold.running() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no hold started: {}", line(h));
}

/// Hold the next worker at its start until the sender sends or goes.
fn gate(h: &mut Shell) -> Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    h.state_mut().state.post_jobs.hold.before = Some(Box::new(move || { let _ = rx.recv(); }));
    tx
}

/// A change of the document that the cheap stamp and the key both see.
fn edit(h: &mut Shell) {
    h.state_mut().state.doc_version += 1;
}

/// A real edit of the contour's depth, as a command (undoable).
fn depth(h: &mut Shell, z: f64) {
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let mut params = model::operation_of(&st.world, &e).expect("op").params.clone();
    if let OpParams::Contour { bottom_z, .. } = &mut params {
        *bottom_z = Height::fixed(z);
    }
    st.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    h.run_steps(3);
}

fn hold_rows(h: &Shell) -> usize {
    rows::collect(&h.state().state).iter().filter(|r| r.cause.starts_with("The post refuses")).count()
}

/// A frame runs no post: with the job on, the hold is on a worker and the
/// window runs none; with it off, the window runs it, as before.
#[test]
fn the_dialog_runs_no_post_in_the_frame() {
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), in_window(&h)), (1, 0), "one hold, on a worker: {}", line(&h));
    assert_eq!(line(&h), "Verification: passed");
    h.run_steps(5);
    assert_eq!((starts(&h), in_window(&h)), (1, 0), "a still frame runs nothing");
    let mut h = postable();
    h.state_mut().state.post_jobs.background = false;
    open(&mut h);
    assert_eq!((starts(&h), in_window(&h)), (0, 1), "background off: the window holds, at once");
    assert_eq!(line(&h), "Verification: passed");
}

/// Edits ask again and again; one hold starts when they stop for the wait.
#[test]
fn a_changed_input_starts_one_hold_after_the_debounce() {
    let mut h = postable();
    background(&mut h, LONG);
    open(&mut h);
    for _ in 0..3 {
        edit(&mut h);
        h.run_steps(2);
    }
    assert_eq!(starts(&h), 0, "no hold while the wait stands");
    assert!(h.state().state.post_jobs.hold.waiting());
    h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
    settle_hold(&mut h);
    assert_eq!(starts(&h), 1, "one hold for three edits");
    assert_eq!(line(&h), "Verification: passed");
    edit(&mut h);
    settle_hold(&mut h);
    assert_eq!(starts(&h), 2, "a second, different edit asks again");
}

/// Waiting or running, the line says checking: nothing in the dialog says
/// passed or ready (an operation row has the state of its path only), no
/// reason row, also when an older reading was a pass.
#[test]
fn checking_is_never_ready() {
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    tab(&mut h, PostDialogTab::Operations);
    // The one word that says "ready" is "passed". The row of the operation
    // has the state of its path (this one has a note to read), before and
    // after, and claims no check.
    let ready = |h: &Shell| texts(h).iter().any(|t| t.contains("passed") || t.contains("Ready"));
    assert!(has(&h, "Verification: passed") && has(&h, "Review") && ready(&h), "{:?}", texts(&h));
    background(&mut h, LONG);
    edit(&mut h);
    h.run_steps(3);
    assert_eq!(line(&h), "Verification: checking", "{:?}", texts(&h));
    assert!(!ready(&h), "{:?}", texts(&h));
    tab(&mut h, PostDialogTab::Settings);
    assert_eq!(line(&h), "Verification: checking");
    assert!(!ready(&h), "{:?}", texts(&h));
    assert!(!Verdict::Checking.passed() && Verdict::Checking.count().is_none());
}

/// A refusal read for an older document gives no card row while the new
/// hold runs; the row returns with the new answer.
#[test]
fn checking_shows_no_issue_row_from_an_older_hold() {
    let mut h = shell_harness();
    background(&mut h, Duration::ZERO);
    open(&mut h);
    settle_hold(&mut h);
    assert!(line(&h).starts_with("Verification: failed"), "{}", line(&h));
    assert_eq!(hold_rows(&h), 1, "the card has the hold's text");
    background(&mut h, LONG);
    edit(&mut h);
    h.run_steps(3);
    assert_eq!(line(&h), "Verification: checking");
    assert_eq!(hold_rows(&h), 0, "the older reading gives no row");
    h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
    settle_hold(&mut h);
    assert_eq!(hold_rows(&h), 1, "the new answer gives it again");
}

/// The key is read when the copy is made: an edit between the ask and the
/// start gives a hold of the new document, and going back to the old
/// document (undo) never shows the new document's answer.
#[test]
fn the_hold_key_is_taken_with_its_copy() {
    let mut h = shell_harness();
    background(&mut h, LONG);
    open(&mut h);
    assert!(h.state().state.post_jobs.hold.waiting(), "asked for the refused seed");
    make_the_seed_postable(&mut h);
    let st = &mut h.state_mut().state;
    st.post_jobs.hold.debounce = Duration::ZERO;
    h.run_steps(2);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed", "the hold is of the document as it is");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Undo);
    st.pending.push_back(CommandKind::Undo);
    background(&mut h, LONG);
    h.run_steps(3);
    assert_ne!(line(&h), "Verification: passed", "an older document is not judged by a newer answer");
}

/// An answer for a document that moved on while the worker ran is dropped.
/// The edit comes with no frame in between, so the worker's answer lands on
/// the changed document (a frame would drop the hold before).
#[test]
fn a_hold_for_an_older_key_is_dropped() {
    let mut h = postable();
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    edit(&mut h);
    drop(release);
    for _ in 0..3000 {
        h.state_mut().state.advance_hold();
        if !h.state().state.post_jobs.hold.running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!h.state().state.post_jobs.hold.running(), "the answer arrived");
    assert!(h.state().state.post_jobs.hold.reading().is_none(), "the old answer is not kept");
    background(&mut h, LONG);
    h.run_steps(2);
    assert_eq!(line(&h), "Verification: checking");
}

/// A press of Post drops the running hold; its answer is not kept, and the
/// post is not held up.
#[test]
fn post_cancels_a_running_hold() {
    let mut h = postable();
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    let path = std::env::temp_dir().join(format!("camcraft-7054-s4-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::PostProgramFile(path.clone()));
    st.drain_actions();
    assert!(!st.post_jobs.hold.running() && !st.post_jobs.hold.waiting(), "the press dropped the hold");
    drop(release);
    st.settle();
    assert!(path.exists(), "the post wrote: {}", *st.status);
    let _ = std::fs::remove_file(&path);
    assert!(st.post_jobs.hold.reading().is_none(), "the dropped hold kept no answer");
}

/// Undo and redo are new documents for the hold, never the older reading.
#[test]
fn undo_and_redo_ask_again() {
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed");
    depth(&mut h, 28.0);
    settle_hold(&mut h);
    assert!(line(&h).starts_with("Verification: not run") || line(&h).starts_with("Verification: failed"), "{}", line(&h));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed", "undo is judged again");
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(2);
    settle_hold(&mut h);
    assert!(!line(&h).starts_with("Verification: passed"), "redo is judged again: {}", line(&h));
    assert_eq!(starts(&h), 4, "one hold for each state");
}

/// A document that does not copy holds in the window, with a verdict.
#[test]
fn a_document_that_does_not_copy_holds_in_the_window() {
    let mut h = postable();
    camcraft_app::session_files::add_post("s4-fallback.cps", "// unused").unwrap();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), in_window(&h)), (0, 1), "{}", line(&h));
    assert!(line(&h).starts_with("Verification: ") && line(&h) != "Verification: checking");
}

/// A native Agie job checks through its own writer: the window holds it.
#[test]
fn an_agie_job_holds_in_the_window() {
    let mut h = postable();
    camcraft_app::posting::post_set(&h.state_mut().state.world, &camcraft_app::schema::PostRef::Named(camcraft_app::posting::agie::POST.into()));
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), in_window(&h)), (0, 1), "{}", line(&h));
    assert_ne!(line(&h), "Verification: checking");
}

/// A hold that stops without an answer (a panic) reads as failed.
#[test]
fn a_hold_that_panics_is_never_a_pass() {
    let mut h = postable();
    h.state_mut().state.post_jobs.hold.before = Some(Box::new(|| panic!("a test panic")));
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), in_window(&h)), (1, 0));
    assert!(line(&h).starts_with("Verification: failed"), "{}", line(&h));
    assert_eq!(hold_rows(&h), 1, "the card says why");
}

/// A change in the dialog that Post applies first is judged in the frame
/// (a compare, no post) and starts no hold.
#[test]
fn an_unapplied_change_starts_no_hold() {
    let mut h = postable();
    background(&mut h, LONG);
    open(&mut h);
    h.state_mut().state.post_dialog.as_mut().expect("open").program_comment = "CHANGED".into();
    h.run_steps(3);
    assert_eq!(line(&h), "Verification: not run - apply the changes to check them");
    assert!(!h.state().state.post_jobs.hold.waiting() || starts(&h) == 0);
    assert_eq!(starts(&h), 0);
}

/// Evidence: the dialog's line while checking, passed and failed. Opt-in.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7054_S4_SHOTS_OUT"]
fn render_post_hold_evidence_7054_s4() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7054_S4_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        background(&mut h, LONG);
        open(&mut h);
        tab(&mut h, PostDialogTab::Operations);
        h.render().expect("render").save(out.join(format!("{theme}_checking.png"))).expect("save image");
        h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
        settle_hold(&mut h);
        h.render().expect("render").save(out.join(format!("{theme}_failed.png"))).expect("save image");
        make_the_seed_postable(&mut h);
        settle_hold(&mut h);
        h.render().expect("render").save(out.join(format!("{theme}_passed.png"))).expect("save image");
    }
}
