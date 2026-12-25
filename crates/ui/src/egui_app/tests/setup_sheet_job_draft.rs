//! #6877: the sheet-job checklist's draft ends with its document and with
//! its setup. An allowance stated in one document is no answer in the next
//! one, though the first setup of each wears the same name.
//! Provenance: our own page law; no vendor material consulted.

use super::setup_settings_page::{open, setups, state_allowance};
use super::*;
use crate::egui_app::setup_sheet_job_row::{ALLOWANCE_HINT, ALLOWANCE_LABEL, APPLY};
use camcraft_app::sheet_job::{self, ALLOWANCE_UNSTATED};
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn run(h: &mut H, action: CommandKind) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(action);
    st.drain_actions();
}

/// File > New. A clean document skips the unsaved-changes prompt (#107).
fn new_document(h: &mut H) {
    h.state_mut().state.history.mark_clean();
    run(h, CommandKind::NewDocument);
    assert_eq!(h.state().state.status, "new document");
}

fn new_setup(h: &mut H) {
    run(h, CommandKind::CreateSetup { name: None, datum_from: None });
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), ["Setup1"], "the same name again");
}

fn apply(h: &mut H) {
    h.get_by_label(APPLY).click();
    h.run_steps(3);
}

/// The empty text field, not the number field, is what the page shows.
fn asks_for_the_allowance(h: &H) -> bool {
    h.query_all_by_label(ALLOWANCE_LABEL).any(|n| {
        let n = n.accesskit_node();
        n.role() == egui::accesskit::Role::TextInput && n.value().is_none_or(|v| v.is_empty() || v == ALLOWANCE_HINT)
    })
}

/// `Setup1`'s page asks for the allowance, and Apply refuses without one.
#[track_caller]
fn assert_unstated(h: &mut H, when: &str) {
    open(h, "Setup1");
    assert!(sheet_job::of(&h.state().state.world, "Setup1").is_none(), "{when}: no job to start with");
    assert!(asks_for_the_allowance(h), "{when}: the allowance row is empty");
    apply(h);
    let st = &h.state().state;
    assert_eq!(st.status, ALLOWANCE_UNSTATED, "{when}");
    assert_eq!(sheet_job::of(&st.world, "Setup1"), None, "{when}: no job from another draft's allowance");
}

/// A page whose user stated 2 mm, applied or not.
fn stated(applied: bool) -> H {
    let mut h = setups(1, "Setup1");
    open(&mut h, "Setup1");
    state_allowance(&mut h, "2");
    assert!(!asks_for_the_allowance(&h), "2 mm is stated");
    if applied {
        apply(&mut h);
        let job = sheet_job::of(&h.state().state.world, "Setup1");
        assert_eq!(job.map(|j| j.allowance), Some(2.0), "{}", h.state().state.status);
    }
    h
}

#[test]
fn a_new_document_does_not_take_the_old_documents_allowance() {
    for applied in [false, true] {
        let mut h = stated(applied);
        new_document(&mut h);
        new_setup(&mut h);
        assert_unstated(&mut h, &format!("New, applied before: {applied}"));
    }
}

#[test]
fn an_opened_document_does_not_take_the_old_documents_allowance() {
    let path = std::env::temp_dir().join(format!("camcraft-6877-draft-{}.camproj", std::process::id()));
    let mut saved = setups(1, "Setup1");
    run(&mut saved, CommandKind::SaveProjectFile(path.clone()));
    assert!(saved.state().state.status.starts_with("saved"), "{}", saved.state().state.status);
    for applied in [false, true] {
        let mut h = stated(applied);
        run(&mut h, CommandKind::OpenProjectFile(path.clone()));
        assert!(h.state().state.status.starts_with("opened"), "{}", h.state().state.status);
        assert_unstated(&mut h, &format!("Open, applied before: {applied}"));
    }
    let _ = std::fs::remove_file(&path);
}

/// Text typed but not committed is part of the draft: it ends too.
#[test]
fn typed_text_does_not_cross_into_a_new_document() {
    let mut h = setups(1, "Setup1");
    open(&mut h, "Setup1");
    state_allowance(&mut h, "9"); // past the limit: it stays typed, and states nothing
    assert!(h.query_by_label_contains("Enter a number from 0 to 5 mm").is_some());
    new_document(&mut h);
    new_setup(&mut h);
    open(&mut h, "Setup1");
    assert!(h.query_by_label_contains("Enter a number from 0 to 5 mm").is_none(), "the old text is gone");
    assert_unstated(&mut h, "New after typed text");
}

#[test]
fn a_setup_made_again_under_the_same_name_asks_again() {
    let mut h = stated(true);
    run(&mut h, CommandKind::DeleteSetup("Setup1".into()));
    assert!(camcraft_app::setup::names(&h.state().state.world).is_empty(), "{}", h.state().state.status);
    new_setup(&mut h);
    assert_unstated(&mut h, "the setup made again");
}

/// #8205: Escape drops the typed text and states nothing, a legal number
/// and one past the limit alike. The field then takes a new answer.
#[test]
fn escape_in_the_empty_allowance_field_states_nothing() {
    for typed in ["2", "9"] {
        let mut h = setups(1, "Setup1");
        open(&mut h, "Setup1");
        let id = h
            .query_all_by_label(ALLOWANCE_LABEL)
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput)
            .expect("an empty allowance field")
            .accesskit_node()
            .id();
        h.get_by(|n| n.id() == id).click();
        h.run_steps(2);
        h.get_by(|n| n.id() == id).type_text(typed);
        h.run_steps(2);
        assert!(!asks_for_the_allowance(&h), "{typed} is in the field");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(h.query_by_label_contains("Enter a number from 0 to 5 mm").is_none(), "{typed}: no text is left to refuse");
        assert_unstated(&mut h, &format!("Escape after {typed}"));
        state_allowance(&mut h, "3");
        apply(&mut h);
        let job = sheet_job::of(&h.state().state.world, "Setup1");
        assert_eq!(job.map(|j| j.allowance), Some(3.0), "{typed}: {}", h.state().state.status);
    }
}

/// The draft still lives as long as its own setup: leaving the page and
/// coming back keeps what the user stated.
#[test]
fn the_draft_stays_while_its_setup_and_document_do() {
    let mut h = setups(2, "Setup1");
    open(&mut h, "Setup1");
    state_allowance(&mut h, "2");
    open(&mut h, "Setup2");
    assert!(asks_for_the_allowance(&h), "the other setup has its own draft");
    open(&mut h, "Setup1");
    apply(&mut h);
    let job = sheet_job::of(&h.state().state.world, "Setup1");
    assert_eq!(job.map(|j| j.allowance), Some(2.0), "{}", h.state().state.status);
}
