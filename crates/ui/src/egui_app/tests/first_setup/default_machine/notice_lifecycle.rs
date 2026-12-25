//! Issues rows for the interactive setup default as the document changes.
//! Provenance: our own setup and machine library behavior (#6570).

use camcraft_app::{posting, project, setup, setup_mount};

use super::{
    assignment_rows, blank_harness, create, fresh_state, implicit_face, CommandKind,
    EditOperationParams, State, MACHINE, SKIP_STATUS,
};
use crate::egui_app::issues_card::rows::{self, IssueRow, Level};
use crate::unsaved::UnsavedChoice;

const MISSING: &str = "missing-default-lifecycle.mch";

fn missing_default() -> State {
    let mut state = fresh_state();
    state.session_prefs.library.default_machine = Some(MISSING.into());
    create(&mut state);
    state
}

#[test]
fn default_machine_refusal_goes_when_a_machine_is_chosen() {
    let mut state = missing_default();
    assert_eq!(assignment_rows(&state, MISSING).len(), 1);

    state.run(CommandKind::LoadBuiltinMachine(MACHINE.into()));
    assert_eq!(
        setup_mount::machine_of(&state.world, Some("Setup1")).0,
        posting::builtin_path(MACHINE),
    );
    let rows = assignment_rows(&state, MISSING);
    assert!(rows.is_empty(), "the inherited machine resolves the refusal: {rows:?}");
}

#[test]
fn a_setup_machine_resolves_only_its_own_default_refusal() {
    let mut state = missing_default();
    create(&mut state);
    assert_eq!(assignment_rows(&state, MISSING).len(), 2);

    state.run(CommandKind::LoadBuiltinMachine(MACHINE.into()));
    assert_eq!(
        setup_mount::own_machine(&state.world, Some("Setup2")).expect("the setup owns its machine").path,
        posting::builtin_path(MACHINE),
    );
    let rows = assignment_rows(&state, MISSING);
    assert_eq!(rows.len(), 1, "only the other setup still has a refusal: {rows:?}");
    assert!(rows[0].starts_with("Setup1 has no machine"), "{rows:?}");
}

#[test]
fn a_deleted_setup_does_not_leave_its_refusal_on_a_new_setup_of_the_same_name() {
    for recreate in [false, true] {
        let mut state = missing_default();
        assert_eq!(assignment_rows(&state, MISSING).len(), 1);

        state.run(CommandKind::DeleteSetup("Setup1".into()));
        assert!(setup::names(&state.world).is_empty());
        if recreate {
            state.session_prefs.library.default_machine = None;
            state.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
            assert_eq!(setup::names(&state.world), ["Setup1"]);
        }
        let rows = assignment_rows(&state, MISSING);
        assert!(rows.is_empty(), "the deleted setup no longer has a row: {rows:?}");
    }
}

#[test]
fn default_machine_refusal_goes_on_undo_and_does_not_duplicate_on_redo() {
    let mut state = missing_default();
    assert_eq!(assignment_rows(&state, MISSING).len(), 1);

    for _ in 0..2 {
        state.run(CommandKind::Undo);
        assert!(setup::names(&state.world).is_empty());
        let rows = assignment_rows(&state, MISSING);
        assert!(rows.is_empty(), "undo removes the setup and its refusal: {rows:?}");

        state.run(CommandKind::Redo);
        assert_eq!(setup::names(&state.world), ["Setup1"]);
        assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
        let rows = assignment_rows(&state, MISSING);
        assert!(rows.is_empty(), "the recreated setup does not inherit the old refusal: {rows:?}");
    }
}

#[test]
fn opening_a_project_with_the_same_setup_name_drops_the_old_refusal() {
    let mut state = missing_default();
    assert_eq!(assignment_rows(&state, MISSING).len(), 1);

    let mut next = fresh_state();
    create(&mut next);
    let saved = project::save_text(&next.world).expect("save the second project");
    let folder = super::super::super::machines_edit::user_dir("default-notice-new-project");
    let path = folder.join("another.camproj");
    std::fs::write(&path, saved).expect("write project");
    state.run(CommandKind::OpenProjectFile(path.clone()));
    std::fs::remove_dir_all(folder).expect("remove project fixture");

    assert_eq!(state.project_path.as_ref(), Some(&path));
    assert_eq!(setup::names(&state.world), ["Setup1"]);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    let rows = assignment_rows(&state, MISSING);
    assert!(rows.is_empty(), "the open project has its own Setup1: {rows:?}");
}

#[test]
fn a_new_project_clears_the_refusal_and_skip_note() {
    let mut state = fresh_state();
    set_default_with_implicit_face(&mut state);
    create(&mut state);
    state.session_prefs.library.default_machine = Some(MISSING.into());
    create(&mut state);
    assert_one_skip_note(&state);
    assert_eq!(assignment_rows(&state, MISSING).len(), 1);

    state.run(CommandKind::NewDocument);
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    assert!(setup::names(&state.world).is_empty());
    assert!(assignment_rows(&state, MISSING).is_empty());
    assert!(note_rows(&state).is_empty());
    assert_eq!(state.issues_view.reasons.default_machine_notice_stats(), (0, 0));
}

#[test]
fn default_machine_notice_checks_run_once_per_changed_document_with_entries() {
    let mut state = missing_default();
    assert_eq!(state.issues_view.reasons.default_machine_notice_stats(), (1, 0));

    for _ in 0..3 {
        assert_eq!(assignment_rows(&state, MISSING).len(), 1);
        assert_eq!(state.issues_view.reasons.default_machine_notice_stats(), (1, 1));
    }

    state.run(CommandKind::LoadBuiltinMachine(MACHINE.into()));
    for _ in 0..3 {
        assert!(assignment_rows(&state, MISSING).is_empty());
        assert_eq!(state.issues_view.reasons.default_machine_notice_stats(), (0, 2));
    }
}

fn set_default_with_implicit_face(state: &mut State) {
    implicit_face(state);
    state.session_prefs.library.default_machine = Some(posting::builtin_path(MACHINE));
}

fn note_rows(state: &State) -> Vec<IssueRow> {
    rows::collect(state).into_iter()
        .filter(|row| row.cause.contains("default machine was not set"))
        .collect()
}

fn assert_one_skip_note(state: &State) {
    let rows = note_rows(state);
    assert_eq!(rows.len(), 1, "only the first setup skipped the default: {rows:?}");
    assert_eq!(rows[0].level, Level::Note, "{}", rows[0].cause);
    assert!(rows[0].cause.starts_with("Setup1"), "{}", rows[0].cause);
}

#[test]
fn the_skip_note_survives_two_queued_setups_with_a_suppressed_operation() {
    let mut h = blank_harness();
    let state = &mut h.state_mut().state;
    set_default_with_implicit_face(state);
    let suppress = EditOperationParams::with_suppressed(&state.world, "Face1", true).expect("suppress Face1");
    state.history.execute(&state.world, suppress);
    for _ in 0..2 {
        state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.run_steps(3);

    let state = &h.state().state;
    assert_eq!(setup::names(&state.world), ["Setup1", "Setup2"]);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup2")).0, posting::builtin_path(MACHINE));
    assert!(state.status.contains("Setup2 created"), "{}", state.status);
    assert_one_skip_note(state);
}

#[test]
fn a_skip_note_stands_during_import_progress_until_a_machine_is_chosen() {
    let mut h = blank_harness();
    let state = &mut h.state_mut().state;
    set_default_with_implicit_face(state);
    create(state);
    assert_eq!(state.status, SKIP_STATUS);
    assert_one_skip_note(state);

    let (_tx, rx) = std::sync::mpsc::channel();
    state.import_with_for_test("bracket.step".into(), rx);
    state.age_import_for_test();
    h.run_steps(3);

    let state = &mut h.state_mut().state;
    assert!(state.import_in_progress());
    assert!(state.status.starts_with("importing bracket…"), "{}", state.status);
    assert_one_skip_note(state);
    state.run(CommandKind::LoadBuiltinMachine(MACHINE.into()));
    assert!(note_rows(state).is_empty(), "a machine resolves the note");
}

#[test]
fn the_skip_note_goes_when_its_setup_is_deleted() {
    let mut state = fresh_state();
    set_default_with_implicit_face(&mut state);
    create(&mut state);
    assert_one_skip_note(&state);

    state.run(CommandKind::DeleteOperation("Face1".into()));
    state.run(CommandKind::DeleteSetup("Setup1".into()));
    assert!(setup::names(&state.world).is_empty());
    assert!(note_rows(&state).is_empty(), "deletion resolves the note");
}

#[test]
fn the_default_is_skipped_when_the_only_implicit_operation_failed() {
    let mut h = blank_harness();
    let state = &mut h.state_mut().state;
    set_default_with_implicit_face(state);
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_jobs.run_with("Face1", rx);
    let error = camcraft_app::commands::CommandError::Machining("Face1: the test refuses it".into());
    tx.send(Err(error)).expect("the generation worker reports the failure");
    h.run_steps(3);

    let state = &mut h.state_mut().state;
    let failed = rows::collect(state).into_iter().any(|row| {
        row.operation() == Some("Face1") && row.level == Level::Failed && row.cause.contains("the test refuses it")
    });
    assert!(failed, "the only operation failed before setup creation");
    assert!(setup::names(&state.world).is_empty());
    create(state);
    assert_eq!(state.status, SKIP_STATUS);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    assert_one_skip_note(state);
}
