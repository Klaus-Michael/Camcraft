//! Multi-document lifecycle pins (#7030).
//! Gate map (M4.4): covers state::documents_ui, state::unsaved,
//! state::state_save, ui::mcp_host.

use std::path::PathBuf;

use camcraft_app::commands::SetUnits;
use camcraft_app::units::Unit;

use super::{CommandKind, State};
use crate::file_pick::{PickFor, PickedFile};
use crate::unsaved::UnsavedChoice;

fn dirty(state: &mut State) {
    let command = SetUnits::new(&state.world, Unit::Inches).expect("set units");
    state.history.execute(&state.world, command);
    assert!(state.history.is_dirty());
}

#[test]
fn new_reuses_an_untouched_blank_document() {
    use camcraft_app::commands::{color_vision_of, color_vision_set, theme_of, theme_set};
    use camcraft_app::schema::{ColorVision, ThemeRef};

    let mut state = State::new();
    let id = state.document_id();
    theme_set(&mut state.session_prefs, &ThemeRef::Named("light".into()));
    color_vision_set(&mut state.session_prefs, ColorVision::Deutan);
    state.debug_v2_paths = true;
    state.new_document();
    assert_eq!(state.document_count(), 1);
    assert_eq!(state.document_id(), id);
    assert!(!state.history.is_dirty());
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Named("light".into()));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Deutan);
    assert!(state.debug_v2_paths);
}

#[test]
fn new_after_work_opens_a_tab_and_switching_keeps_the_world_and_history() {
    let mut state = State::new();
    let first = state.document_id();
    dirty(&mut state);
    state.project_path = Some(PathBuf::from("first.camproj"));
    state.ai_chat.prompt_draft = "first document prompt".into();
    state.new_document();
    let second = state.document_id();
    assert_ne!(second, first);
    assert_eq!(state.document_count(), 2);
    assert!(state.history.is_empty());
    assert!(state.project_path.is_none());
    assert!(state.ai_chat.prompt_draft.is_empty());
    assert!(state.activate_document(first));
    assert_eq!(state.project_path, Some(PathBuf::from("first.camproj")));
    assert_eq!(state.history.done_len(), 1);
    assert_eq!(state.ai_chat.prompt_draft, "first document prompt");
    assert!(state.activate_document(second));
    assert!(state.history.is_empty());
    assert!(state.project_path.is_none());
}

#[test]
fn duplicate_and_failed_open_do_not_create_extra_tabs() {
    let mut state = State::new();
    let first = state.document_id();
    state.project_path = Some(PathBuf::from("repeat.camproj"));
    state.new_document();
    assert_eq!(state.document_count(), 2);
    state.open_project_path(PathBuf::from("repeat.camproj"));
    assert_eq!(state.document_id(), first);
    assert_eq!(state.document_count(), 2);
    assert!(state.status.contains("already open"));

    let before = state.document_id();
    state.open_project_path(PathBuf::from("missing-project.camproj"));
    assert_eq!(state.document_id(), before);
    assert_eq!(state.document_count(), 2);
    assert!(state.status.starts_with("open failed"));
}

#[test]
fn application_state_crosses_a_document_switch() {
    use camcraft_app::commands::{color_vision_of, color_vision_set, theme_of, theme_set};
    use camcraft_app::operation::planner_choice;
    use camcraft_app::schema::{ColorVision, ThemeRef};

    let mut state = State::new();
    let first = state.document_id();
    state.gpu_line = Some("test gpu".into());
    state.custom_titlebar = true;
    state.browser_build = true;
    theme_set(&mut state.session_prefs, &ThemeRef::Named("light".into()));
    color_vision_set(&mut state.session_prefs, ColorVision::Deutan);
    state.debug_v2_paths = true;
    state.mouse_mapping = Some("left".into());
    state.ribbon_view.folded = true;
    state.project_path = Some(PathBuf::from("one.camproj"));
    state.new_document();
    let second = state.document_id();
    assert_eq!(state.gpu_line.as_deref(), Some("test gpu"));
    assert!(state.custom_titlebar);
    assert!(state.browser_build);
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Named("light".into()));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Deutan);
    assert!(state.debug_v2_paths);
    assert_eq!(state.mouse_mapping.as_deref(), Some("left"));
    assert!(state.ribbon_view.folded);
    state.sync_planner_choice();
    assert!(planner_choice::planner_choice(&state.world));
    theme_set(&mut state.session_prefs, &ThemeRef::Dark);
    state.debug_v2_paths = false;
    state.mouse_mapping = Some("right".into());
    state.ribbon_view.folded = false;
    assert!(state.activate_document(first));
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Dark);
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Deutan);
    assert!(!state.debug_v2_paths);
    assert_eq!(state.mouse_mapping.as_deref(), Some("right"));
    assert!(!state.ribbon_view.folded);
    state.sync_planner_choice();
    assert!(!planner_choice::planner_choice(&state.world));
    assert!(state.activate_document(second));
    state.sync_planner_choice();
    assert!(!planner_choice::planner_choice(&state.world));
}

#[test]
fn document_view_and_picker_state_stay_with_their_tab() {
    let mut state = State::new();
    let first = state.document_id();
    state.project_path = Some(PathBuf::from("first.camproj"));
    state.show_machine = true;
    state.open_post_window("Setup1");
    state.op_ui.name = "first-op".into();
    crate::tilt_face_pick::arm(&mut state);
    state.stock_dims.builds.set(3);
    state.new_document();
    let second = state.document_id();
    assert!(!state.show_machine);
    assert!(state.post_window.is_none());
    assert!(state.tilt_face.is_none());
    assert_eq!(state.stock_dims.builds.get(), 0);
    state.open_post_window("Setup2");
    state.stock_dims.builds.set(7);
    assert!(state.activate_document(first));
    assert!(state.show_machine);
    assert_eq!(state.post_window.as_deref(), Some("Setup1"));
    assert!(crate::tilt_face_pick::collecting(&state));
    assert_eq!(state.stock_dims.builds.get(), 3);
    assert!(state.activate_document(second));
    assert!(!state.show_machine);
    assert_eq!(state.post_window.as_deref(), Some("Setup2"));
    assert!(state.tilt_face.is_none());
    assert_eq!(state.stock_dims.builds.get(), 7);
}

#[test]
fn a_late_picker_result_returns_to_the_document_that_opened_it() {
    let mut state = State::new();
    let first = state.document_id();
    state.project_path = Some(PathBuf::from("first.camproj"));
    state.new_document();
    assert_ne!(state.document_id(), first);
    state.run(CommandKind::OpenPicked(PickedFile {
        purpose: PickFor::Project,
        owner: Some(first),
        name: "broken.camproj".into(),
        bytes: Ok(b"not a project".to_vec()),
    }));
    assert_eq!(state.document_id(), first);
    assert!(state.status.starts_with("open failed"));
}

#[test]
fn close_of_a_dirty_document_asks_and_cancel_keeps_it() {
    let mut state = State::new();
    dirty(&mut state);
    let id = state.document_id();
    state.request_close_document(id);
    assert!(matches!(
        state.unsaved_prompt,
        Some(CommandKind::CloseDocument(held)) if held == id
    ));
    assert_eq!(state.document_count(), 1);
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::Cancel));
    assert!(state.unsaved_prompt.is_none());
    assert_eq!(state.document_count(), 1);
    assert!(state.history.is_dirty());
}

#[test]
fn close_dont_save_replaces_the_last_document_with_a_blank() {
    let mut state = State::new();
    dirty(&mut state);
    let closed = state.document_id();
    let version = state.doc_version;
    state.request_close_document(closed);
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    assert_eq!(state.document_count(), 1);
    assert_ne!(state.document_id(), closed);
    assert!(!state.history.is_dirty());
    assert!(state.project_path.is_none());
    assert!(state.home_page.is_some());
    assert!(state.doc_version > version);
}

#[test]
fn closing_a_clean_last_tab_advances_the_revision_and_opens_home() {
    let mut state = State::new();
    for _ in 0..2 {
        let id = state.document_id();
        let version = state.doc_version;
        crate::actions::close_document(&mut state, id);
        state.drain_actions();
        assert_ne!(state.document_id(), id);
        assert!(state.doc_version > version);
        assert_eq!(state.home_page, Some(state.doc_version));
        assert!(state.unsaved_prompt.is_none());
        assert!(!state.history.is_dirty());
    }
}

#[test]
fn quit_walks_every_dirty_document_before_it_exits() {
    let mut state = State::new();
    dirty(&mut state);
    let first = state.document_id();
    state.project_path = Some(PathBuf::from("first.camproj"));
    state.new_document();
    dirty(&mut state);
    state.project_path = Some(PathBuf::from("second.camproj"));
    let second = state.document_id();

    state.run(CommandKind::Quit);
    assert_eq!(state.document_id(), second);
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::Quit)));
    assert!(!state.request_quit);

    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    assert_eq!(state.document_id(), first);
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::Quit)));
    assert!(!state.request_quit);

    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    assert!(state.request_quit);
    assert!(state.unsaved_prompt.is_none());
}

#[test]
fn cancel_quit_keeps_every_document_and_cancels_the_sequence() {
    let mut state = State::new();
    state.project_path = Some(PathBuf::from("one.camproj"));
    dirty(&mut state);
    state.new_document();
    dirty(&mut state);
    state.request_quit_documents();
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::Cancel));
    assert!(!state.request_quit);
    assert!(state.unsaved_prompt.is_none());
    assert_eq!(state.document_count(), 2);
    let id = state.document_id();
    state.request_close_document(id);
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::CloseDocument(held)) if held == id));
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::Cancel));
    state.request_quit_documents();
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::Quit)));
}

#[test]
fn quit_during_a_close_prompt_does_not_arm_the_quit_sequence() {
    let mut state = State::new();
    dirty(&mut state);
    let id = state.document_id();
    state.request_close_document(id);
    state.run(CommandKind::Quit);
    assert!(!state.request_quit);
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::CloseDocument(held)) if held == id));
    state.run(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    assert!(!state.request_quit);
    assert_ne!(state.document_id(), id);
    let next = state.document_id();
    state.request_close_document(next);
    assert!(state.status.contains("closed document"), "{}", state.status);
}

#[test]
fn cancelled_save_as_during_quit_releases_the_close_guard() {
    let mut state = State::new();
    dirty(&mut state);
    let id = state.document_id();
    assert!(state.project_path.is_none());
    state.request_quit_documents();
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::Quit)));
    state.resolve_unsaved_with(UnsavedChoice::Save, |_| None);
    assert!(!state.request_quit);
    assert!(state.unsaved_prompt.is_none());
    assert!(state.history.is_dirty());
    assert_eq!(state.status, "save cancelled - the document stays open");
    state.request_close_document(id);
    assert!(matches!(state.unsaved_prompt, Some(CommandKind::CloseDocument(held)) if held == id));
}

#[test]
fn read_only_open_keeps_an_existing_dirty_editable_tab() {
    let mut state = State::new();
    dirty(&mut state);
    let first = state.document_id();
    state.project_path = Some(PathBuf::from("existing.camproj"));
    state.new_document();
    state.open_project_read_only(PathBuf::from("existing.camproj"));
    assert_eq!(state.document_id(), first);
    assert!(!state.project_read_only);
    assert!(state.history.is_dirty());
    assert!(state.status.contains("already open"));
}

#[test]
fn save_as_refuses_the_file_of_another_tab_without_writing() {
    let mut state = State::new();
    let dir = std::env::temp_dir().join(format!("camcraft-document-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("test folder");
    let path = dir.join("held.camproj");
    std::fs::write(&path, "OLD").expect("old project");
    state.project_path = Some(path.clone());
    state.new_document();
    let second = state.document_id();
    dirty(&mut state);
    state.save_project_path(path.clone());
    assert_eq!(state.document_id(), second);
    assert_eq!(state.project_path, None);
    assert!(state.history.is_dirty());
    assert!(state.status.contains("save refused"), "{}", state.status);
    assert!(state.issues_view.reasons.get("Save").is_some_and(|reason| reason.contains("open in another document")));
    assert_eq!(std::fs::read_to_string(&path).expect("project"), "OLD");
    std::fs::remove_file(path).expect("remove test project");
    std::fs::remove_dir(dir).expect("remove test folder");
}
