//! #7054 S3 in the shell: the post runs on a worker, nothing is written
//! before it lands, and what it writes and says is what the post in the
//! window writes and says. A worker is held at its start by a channel, so
//! no frame races it.
//! Gate map: covers ui::post_job, ui::egui_app::view_notices::post_card,
//! ui::egui_app::issues_card::jobs (the post's row).
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;

use super::super::structural::painted;
use super::super::*;
use super::make_the_seed_postable;
use crate::egui_app::issues_card::jobs::{self, JobAsk, JobKind};
use crate::egui_app::post_dialog::PostDialogState;
use crate::egui_app::view_notices::post_card::CANCEL_POST;
use crate::post_job::{PostEnd, CANCELLED, CHECKING, STALE, WAITING};
use camcraft_app::document_copy::{NotCopyable, Staged};
use camcraft_app::posting::{self, job::Checked};
use camcraft_app::schema::PostOptions;

type Shell = Harness<'static, ShellUi>;
/// A folder of its own, removed on drop.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-post-job-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        Folder(dir)
    }
    fn nc(&self) -> PathBuf {
        self.0.join("part.nc")
    }
    /// The files and their texts, in name order.
    fn files(&self) -> Vec<(String, String)> {
        let mut out: Vec<_> = std::fs::read_dir(&self.0)
            .expect("folder")
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).expect("text")))
            .collect();
        out.sort();
        out
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The seed with a contour that posts, background posting on.
fn postable() -> Shell {
    let mut h = shell_harness();
    make_the_seed_postable(&mut h);
    h.state_mut().state.post_jobs.background = true;
    h
}

fn press(h: &mut Shell, path: &Path) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::PostProgramFile(path.to_path_buf()));
    st.drain_actions();
}

/// Hold the next worker at its start until the sender sends or goes.
fn hold(h: &mut Shell) -> Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    h.state_mut().state.post_jobs.before = Some(Box::new(move || { let _ = rx.recv(); }));
    tx
}

/// Press Post with the worker held, over an older file.
fn held(h: &mut Shell, dir: &Folder) -> Sender<()> {
    std::fs::write(dir.nc(), "OLD").expect("old file");
    let gate = hold(h);
    press(h, &dir.nc());
    assert!(h.state().state.post_jobs.busy(), "the job runs: {}", *h.state().state.status);
    gate
}

fn assert_old(dir: &Folder) {
    assert_eq!(dir.files(), [("part.nc".to_owned(), "OLD".to_owned())], "the previous file stands, alone");
}

fn assert_stale(h: &Shell, dir: &Folder) {
    let st = &h.state().state;
    assert_old(dir);
    assert_eq!(st.status, format!("post not written - {STALE}"));
    assert_eq!(st.post_refusal.as_ref().map(|r| r.reason.as_str()), Some(STALE), "the refusal stands on screen");
    assert!(st.post_view.is_none(), "the viewer shows no program of an older document");
}

/// What the window holds after a post: the status, the refusal, and the
/// viewer's program, its lines and what was not judged.
type Said = (String, Option<String>, Option<(String, usize, Option<String>)>);

fn said(h: &Shell, dir: &Folder) -> Said {
    let st = &h.state().state;
    (
        st.status.replace(&dir.0.display().to_string(), "DIR"),
        st.post_refusal.as_ref().map(|r| r.reason.clone()),
        st.post_view.as_ref().map(|v| (v.program.clone(), v.line_pos.len(), v.not_judged.clone())),
    )
}

#[test]
fn a_background_post_writes_and_says_what_the_post_in_the_window_does() {
    for per_op in [false, true] {
        let mut h = postable();
        let (a, b) = (Folder::new(&format!("win-{per_op}")), Folder::new(&format!("job-{per_op}")));
        let ask = |d: &Folder| if per_op { CommandKind::PostProgramFolder(d.0.clone()) } else { CommandKind::PostProgramFile(d.nc()) };
        let st = &mut h.state_mut().state;
        st.post_jobs.background = false;
        st.pending.push_back(ask(&a));
        st.drain_actions();
        assert!(!st.post_jobs.busy() && !a.files().is_empty(), "with background off the file is there at once: {}", *st.status);
        let window = said(&h, &a);
        let st = &mut h.state_mut().state;
        st.post_view = None;
        st.post_jobs.background = true;
        st.pending.push_back(ask(&b));
        st.drain_actions();
        assert!(st.post_jobs.busy() && st.post_view.is_none(), "on the job");
        st.settle();
        assert_eq!(b.files(), a.files(), "the same files, byte for byte");
        assert_eq!(said(&h, &b), window, "the same words and the same viewer");
        assert_eq!(h.state().state.post_jobs.ended().map(|e| e.0), Some(PostEnd::Written));
    }
}

/// While the job runs nothing is on the disk, and a still frame computes
/// no part of the post.
#[test]
fn a_still_frame_with_a_running_job_runs_no_post() {
    let (mut h, dir) = (postable(), Folder::new("still"));
    let gate = held(&mut h, &dir);
    assert_eq!(h.state().state.status, CHECKING);
    let before = crate::post_job::document_reads();
    h.run_steps(5);
    assert_eq!(crate::post_job::document_reads(), before, "no post and no copy in a still frame");
    assert_old(&dir);
    drop(gate);
    h.state_mut().state.settle();
    assert!(dir.files()[0].1.contains("M30"), "the program replaced the old file");
    assert_eq!(dir.files().len(), 1);
}

#[test]
fn a_cancelled_post_writes_nothing_and_keeps_the_old_file() {
    let (mut h, dir) = (postable(), Folder::new("cancel"));
    let gate = held(&mut h, &dir);
    h.run_steps(2);
    let words: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(words.iter().any(|t| t == "Posting part.nc") && words.iter().any(|t| t == "copying the document") && words.iter().any(|t| t.starts_with("0:")), "{words:?}");
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let at = h.get_by_label(CANCEL_POST).rect().center();
    assert!(at.x > x0 && at.x < x1 && at.y > (y0 + y1) / 2.0 && at.y < y1, "low in the view: {at:?}");
    h.get_by_label(CANCEL_POST).click();
    h.run_steps(2);
    assert_eq!(h.state().state.status, CANCELLED);
    assert!(h.query_by_label(CANCEL_POST).is_none(), "the card goes");
    // The worker ends after the Cancel: its program has no listener.
    drop(gate);
    h.state_mut().state.post_jobs.join_stopped();
    h.run_steps(3);
    assert_old(&dir);
    assert!(h.state().state.post_view.is_none() && h.state().state.post_refusal.is_none());
}

/// A checked post that is here already when Cancel comes is not written.
#[test]
fn a_cancel_after_the_check_ended_writes_nothing() {
    let (mut h, dir) = (postable(), Folder::new("late-cancel"));
    drop(held(&mut h, &dir));
    h.state_mut().state.post_jobs.wait_checked();
    jobs::apply(&mut h.state_mut().state, JobAsk::CancelPost);
    h.run_steps(3);
    assert_old(&dir);
    let rows = jobs::collect(&h.state().state);
    assert!(matches!(rows[0].kind, JobKind::PostEnded(PostEnd::Cancelled, _)), "{rows:?}");
}

#[test]
fn a_post_whose_document_changed_writes_nothing() {
    let (mut h, dir) = (postable(), Folder::new("edit"));
    let gate = held(&mut h, &dir);
    h.state_mut().state.pending.push_back(CommandKind::RenameOperation { name: "Contour1".into(), label: "Other".into() });
    h.run_steps(2);
    drop(gate);
    h.state_mut().state.settle();
    assert_stale(&h, &dir);
}

#[test]
fn an_undo_during_the_job_makes_it_stale() {
    let (mut h, dir) = (postable(), Folder::new("undo"));
    let gate = held(&mut h, &dir);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    drop(gate);
    h.state_mut().state.settle();
    assert_stale(&h, &dir);
}

/// A change that moves no history and no document version.
fn silent_change(st: &crate::state::State) {
    let now = posting::post_options(&st.world);
    posting::post_options_set(&st.world, PostOptions { skip_stops: !now.skip_stops, ..now });
}

#[test]
fn a_change_the_cheap_stamp_misses_is_caught_by_the_print() {
    let (mut h, dir) = (postable(), Folder::new("silent"));
    let gate = held(&mut h, &dir);
    silent_change(&h.state().state);
    drop(gate);
    h.state_mut().state.settle();
    assert_stale(&h, &dir);
}

/// An edit that is made and taken back gives the same document text, but
/// the stamp moved: the cheap stamp alone refuses it.
#[test]
fn a_document_version_that_moved_is_stale_by_the_stamp_alone() {
    let (mut h, dir) = (postable(), Folder::new("version"));
    let gate = held(&mut h, &dir);
    h.state_mut().state.doc_version += 1;
    drop(gate);
    h.state_mut().state.settle();
    assert_stale(&h, &dir);
}

#[test]
fn a_new_document_cancels_the_post_job() {
    let (mut h, dir) = (postable(), Folder::new("new"));
    let gate = held(&mut h, &dir);
    let st = &mut h.state_mut().state;
    st.discard_confirmed = true;
    st.pending.push_back(CommandKind::NewDocument);
    st.drain_actions();
    assert_eq!(st.status, "new document");
    assert!(!st.post_jobs.busy(), "no post of the old document is in work");
    drop(gate);
    st.post_jobs.join_stopped();
    st.settle();
    assert_old(&dir);
    assert!(st.post_refusal.is_none() && st.post_view.is_none(), "and nothing of it is shown");
}

#[test]
fn a_refusal_from_the_job_reads_as_the_refusal_in_the_window() {
    let (mut h, dir) = (shell_harness(), Folder::new("refused"));
    press(&mut h, &dir.nc());
    let window = said(&h, &dir);
    assert!(window.1.as_ref().is_some_and(|why| why.starts_with("post blocked")), "the seed is refused: {window:?}");
    let st = &mut h.state_mut().state;
    st.post_refusal = None;
    st.post_jobs.background = true;
    press(&mut h, &dir.nc());
    assert!(h.state().state.post_jobs.busy(), "on the job");
    h.state_mut().state.settle();
    assert_eq!(said(&h, &dir), window);
    assert!(dir.files().is_empty());
}

#[test]
fn a_check_that_panics_or_is_lost_is_a_visible_refusal() {
    let (mut h, dir) = (postable(), Folder::new("panic"));
    std::fs::write(dir.nc(), "OLD").expect("old file");
    for lost in [false, true] {
        h.state_mut().state.post_refusal = None;
        h.state_mut().state.post_jobs.before = Some(Box::new(|| panic!("a test panic")));
        press(&mut h, &dir.nc());
        if lost {
            h.state_mut().state.post_jobs.answer(None);
        }
        h.state_mut().state.settle();
        let st = &h.state().state;
        assert_eq!(st.post_refusal.as_ref().map(|r| r.reason.as_str()), Some(posting::job::STOPPED));
        assert_eq!(st.status, "Post refused (nothing was written)");
        assert_old(&dir);
    }
}

/// The copy failed on the worker: the post runs in the window, but only
/// for the document of the press.
#[test]
fn a_failed_copy_posts_in_the_window_and_refuses_when_the_document_changed() {
    for changed in [false, true] {
        let (mut h, dir) = (postable(), Folder::new(&format!("copy-{changed}")));
        let gate = held(&mut h, &dir);
        h.state_mut().state.post_jobs.answer(Some(Checked::NotCopied(NotCopyable { cause: "a test cause".into() })));
        if changed {
            silent_change(&h.state().state);
        }
        h.state_mut().state.settle();
        drop(gate);
        if changed {
            assert_stale(&h, &dir);
        } else {
            let st = &h.state().state;
            assert!(st.status.ends_with("; the post ran in the window: a test cause"), "{}", *st.status);
            assert!(dir.files()[0].1.contains("M30"));
        }
    }
}

/// What the job cannot take posts at once, and the status says why.
#[test]
fn a_document_that_cannot_be_copied_posts_in_the_window_and_says_so() {
    let (mut h, dir) = (postable(), Folder::new("session"));
    camcraft_app::session_files::add_post("session-only.cps", "// a session post\n").expect("session post");
    assert!(Staged::of(&h.state().state.world).is_err());
    press(&mut h, &dir.nc());
    let st = &h.state().state;
    assert!(!st.post_jobs.busy() && dir.nc().exists(), "{}", *st.status);
    assert!(st.status.contains("the post ran in the window: session files are open"), "{}", *st.status);
}

#[test]
fn an_agie_job_posts_in_the_window() {
    let (mut h, dir) = (postable(), Folder::new("agie"));
    let st = &mut h.state_mut().state;
    let agie = camcraft_app::schema::PostRef::Named(posting::agie::POST.into());
    st.history.execute(&st.world, camcraft_app::commands::SelectPost::new(&st.world, agie).expect("the Agie post"));
    press(&mut h, &dir.0.join("JOB"));
    let st = &h.state().state;
    assert!(!st.post_jobs.busy(), "never on the worker: {}", *st.status);
    assert!(st.post_refusal.is_some(), "a mill is no Agie machine: its own refusal, at once");
}

/// A second press ends the first check and waits for its worker; then it
/// posts. If the document changed while it waited, it writes nothing.
#[test]
fn a_second_press_waits_for_the_cancelled_check_and_compares_its_own_document() {
    for changed in [false, true] {
        let (mut h, dir) = (postable(), Folder::new(&format!("second-{changed}")));
        let gate = held(&mut h, &dir);
        let other = dir.0.join("second.nc");
        press(&mut h, &other);
        let started = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&started);
        h.state_mut().state.post_jobs.before = Some(Box::new(move || flag.store(true, Ordering::Relaxed)));
        h.run_steps(2);
        assert_eq!(h.state().state.status, WAITING);
        assert!(h.state().state.post_progress().is_some_and(|p| p.waiting && p.name == "Posting second.nc"));
        if changed {
            silent_change(&h.state().state);
        }
        drop(gate);
        h.state_mut().state.settle();
        assert_eq!(started.load(Ordering::Relaxed), !changed, "a stale press starts no check");
        assert_eq!(std::fs::read_to_string(dir.nc()).expect("first"), "OLD", "the first press writes nothing");
        if changed {
            assert_stale(&h, &dir);
        } else {
            assert!(other.exists(), "{}", *h.state().state.status);
        }
    }
}

/// The Post dialog closes while its post is checked; a refusal brings it
/// back with its word, a written program does not.
#[test]
fn a_refusal_brings_the_post_dialog_back() {
    for refused in [true, false] {
        let mut h = if refused { shell_harness() } else { postable() };
        let dir = Folder::new(&format!("dialog-{refused}"));
        let st = &mut h.state_mut().state;
        st.post_jobs.background = true;
        st.post_dialog = Some(PostDialogState::open(st));
        st.pending.push_back(CommandKind::ApplyPostDialog { edit: Default::default(), post_path: Some(dir.nc()), per_op_dir: None, program_prefix: None });
        st.drain_actions();
        assert!(st.post_jobs.busy() && st.post_dialog.is_none(), "checked without the dialog: {}", *st.status);
        st.settle();
        assert_eq!(st.post_dialog.as_ref().map(|d| d.error.is_some()), refused.then_some(true));
        assert_eq!(dir.nc().exists(), !refused);
    }
}

/// The Jobs tab has the post's row and counts it as a job in work.
#[test]
fn the_jobs_tab_has_the_posts_row() {
    let (mut h, dir) = (postable(), Folder::new("row"));
    let gate = held(&mut h, &dir);
    let rows = jobs::collect(&h.state().state);
    assert!(matches!(&rows[0].kind, JobKind::Post(p) if p.name == "Posting part.nc" && !p.waiting));
    assert_eq!(jobs::JobCounts::of(&rows).active, 1);
    drop(gate);
}
#[path = "post_job/retry.rs"] mod retry;
#[path = "post_job_landing.rs"] mod landing;
#[path = "post_job_documents.rs"] mod documents;
