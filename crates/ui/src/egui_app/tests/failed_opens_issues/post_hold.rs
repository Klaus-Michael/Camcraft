//! #6123: every surface reads one post hold (`operation::post_hold`), the
//! predicate of MCP's status word, verify's `held_by` and the post. The
//! UI counts the same live warnings as MCP, the post dialog never says
//! "Ready" for a refused operation (nor for a clean one before the
//! program's verification passed, #7037), and the hold is computed once per
//! change, not per frame (#2201), with no entry left behind.
//! Provenance: our own tests; no HSMWorks material involved.

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, seeded};
use super::super::*;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::op_status_label;
use crate::operation_state::{OperationState, Word};
use camcraft_app::operation::{OpStatus, post_hold, status_of, status_word};

fn contour(h: &H) -> flecs_ecs::prelude::Entity {
    model::find_by_name(&h.state().state.world, "Contour1").expect("the seed's op")
}

#[test]
fn the_ui_reads_the_same_post_hold_as_mcp_and_the_post_dialog_never_says_ready() {
    let mut h = seeded();
    {
        let (st, e) = (&h.state().state, contour(&h));
        let (os, hold) = (OperationState::of(&st.world, &e), post_hold(&st.world, &e));
        assert!(hold.holds() && hold.blocking > 0, "the seed's shank hits hold the post: {hold:?}");
        assert_eq!((os.word, os.warnings, os.refusing), (Word::PostRefused, hold.warnings, hold.blocking), "{os:?}");
        assert_eq!(status_word(status_of(&st.world, &e), &hold), "unsafe");
        assert_eq!(op_status_label(st, &e, false, true), "Post refused", "a pass does not lift a refusal");
        assert_eq!(op_status_label(st, &e, false, false), "Post refused");
    }
    // A clean path with review notes alone: the post refuses it too.
    generate_shallow(&mut h);
    {
        let (st, e) = (&h.state().state, contour(&h));
        assert_eq!(op_status_label(st, &e, false, true), "Ready", "the clean path is ready after a pass");
        assert_eq!(op_status_label(st, &e, false, false), "Generated", "#7037: never Ready before a pass");
        let mut meta = model::operation_meta_of(&st.world, &e);
        meta.needs_review = vec!["a test review note".into()];
        e.entity_view(&st.world).set(meta);
    }
    h.run_steps(2);
    let (st, e) = (&h.state().state, contour(&h));
    let (os, hold) = (OperationState::of(&st.world, &e), post_hold(&st.world, &e));
    assert_eq!((hold.blocking, hold.review), (0, 1), "{hold:?}");
    assert_eq!(os.word, Word::PostRefused, "{os:?}");
    assert_eq!(os.refusal_line().as_deref(), Some("it needs review before posting"));
    assert_eq!(status_word(status_of(&st.world, &e), &hold), "needs_review");
    assert_eq!(op_status_label(st, &e, false, true), "Post refused");
    assert_eq!(op_status_label(st, &e, true, true), "Suppressed");
}

/// The suppressed arm of `PostHold::holds`: an operation out of the program
/// holds nothing, whatever its warnings, so its word is "ok" and it is not
/// held (MCP and verify read the same `holds`).
#[test]
fn a_suppressed_operation_holds_nothing_whatever_its_warnings() {
    let h = seeded();
    let (w, e) = (&h.state().state.world, contour(&h));
    let mut op = model::operation_of(w, &e).expect("the seed's op");
    op.suppressed = true;
    e.entity_view(w).set(op);
    let hold = post_hold(w, &e);
    assert!(hold.suppressed && hold.blocking > 0, "the shank hits stay counted: {hold:?}");
    assert!(!hold.holds(), "a suppressed op holds nothing: {hold:?}");
    assert_eq!(status_word(OpStatus::Ok, &hold), "ok");
}

/// The hold is computed once per change: frames without an edit reuse it,
/// with the Browser, the operation page, the Debug Info panel and the post
/// dialog's Operations tab all drawing.
#[test]
fn the_post_hold_is_computed_once_per_change_not_per_frame() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.state_mut().dock.float(Tab::DebugInfo, None);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(3);
    if let Some(d) = h.state_mut().state.post_dialog.as_mut() {
        d.tab = PostDialogTab::Operations;
    }
    h.run_steps(3);
    let settled = h.state().state.checks_cache.holds.computed();
    assert!(settled > 0, "the Browser and the band read the hold");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.holds.computed(), settled, "ten frames, no edit: no recheck");
    h.state_mut().state.doc_version += 1;
    h.run_steps(5);
    let edited = h.state().state.checks_cache.holds.computed();
    assert!(edited > settled, "an edit computes the hold again");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.holds.computed(), edited, "and then reuses it");
}

/// No entry outlives its edit revision: the first read at a new revision
/// clears every entry of the last one, so a deleted operation (or a closed
/// document) leaves nothing behind once anything is read again.
#[test]
fn the_post_hold_cache_keeps_no_entry_of_a_deleted_operation() {
    let mut h = seeded();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let _ = st.checks_cache.holds.get(&st.world, &e, st.doc_version);
    assert!(st.checks_cache.holds.entries() > 0, "the seed's operation has an entry");
    let delete = camcraft_app::commands::DeleteOperation::new(&st.world, "Contour1").expect("delete");
    st.history.execute(&st.world, delete);
    st.doc_version += 1;
    let tool = model::find_by_name(&st.world, "EM-0600-4FL").expect("the seed's tool");
    let _ = st.checks_cache.holds.get(&st.world, &tool, st.doc_version);
    assert_eq!(st.checks_cache.holds.entries(), 1, "only the entry read at the new revision");
}

/// The Operations tab reads the shared operation state: a current path on a
/// machine that cannot run its kind reads "Blocked" there, as on the
/// Browser and the operation page, never "Ready".
#[test]
fn the_post_dialog_says_blocked_for_a_current_path_on_a_machine_that_cannot_run_it() {
    use camcraft_app::commands::LoadMachine;
    use camcraft_app::machine::Machine;
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let (st, e) = (&h.state().state, contour(&h));
        assert_eq!(op_status_label(st, &e, false, true), "Ready", "the clean path is ready on the seed's mill");
        assert_eq!(op_status_label(st, &e, false, false), "Generated", "#7037: never Ready before a pass");
    }
    {
        let st = &mut h.state_mut().state;
        let lathe = Machine { kind: Some("lathe".into()), ..Default::default() };
        let cmd = LoadMachine::new(&st.world, "lathe.mch".to_owned(), Some(lathe)).expect("document machine");
        st.history.execute(&st.world, cmd);
        st.doc_version += 1;
    }
    h.run_steps(2);
    let (st, e) = (&h.state().state, contour(&h));
    assert_eq!(OperationState::read(st, &e).word, Word::Blocked);
    assert_eq!(op_status_label(st, &e, false, true), "Blocked", "a pass does not lift a block");
    assert_eq!(op_status_label(st, &e, false, false), "Blocked");
}

/// A current path that skipped edge stretches reads "Incomplete" in the Operations tab (#5942),
/// as on the operation page, not "Ready".
#[test]
fn the_post_dialog_says_incomplete_for_a_path_that_skipped_stretches() {
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let (st, e) = (&h.state().state, contour(&h));
        let mut cache = model::toolpath_of(&st.world, &e).expect("the generated path");
        cache.path.skipped = 2;
        e.entity_view(&st.world).set(cache);
    }
    h.run_steps(2);
    let (st, e) = (&h.state().state, contour(&h));
    assert_eq!(OperationState::read(st, &e).word, Word::Incomplete);
    assert_eq!(op_status_label(st, &e, false, true), "Incomplete", "a pass does not make it complete");
    assert_eq!(op_status_label(st, &e, false, false), "Incomplete");
}

/// #7072 with the owner rule of #6176: the operation page names only the
/// count of lost-coverage notes; the Issues card row carries the note text.
#[test]
fn the_issues_row_names_the_lost_note_and_the_page_line_counts_it() {
    const LOST: &str = "rings: 4 ring entries refused - what hides there stands as rest, reported not cut";
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let (st, e) = (&h.state().state, contour(&h));
        let mut cache = model::toolpath_of(&st.world, &e).expect("the generated path");
        cache.path.notes.push(LOST.to_owned());
        cache.path.lost.push(LOST.to_owned());
        e.entity_view(&st.world).set(cache);
    }
    h.run_steps(2);
    let (st, e) = (&h.state().state, contour(&h));
    let line = OperationState::read(st, &e).incomplete_line().unwrap_or_default();
    assert!(line.contains("1 lost-coverage note") && !line.contains(LOST), "{line}");
    let rows = crate::egui_app::issues_card::rows::collect(st);
    assert!(rows.iter().any(|r| r.cause.contains(&format!("Contour1: Incomplete: {LOST}"))), "{rows:?}");
}
