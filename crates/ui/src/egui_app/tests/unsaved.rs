//! #107's frame tests: a Quit (the window X and Ctrl+Q both queue one)
//! or a document close over unsaved changes raises the Save / Don't Save /
//! Cancel prompt instead of discarding the document, and each answer does
//! what it says - Cancel and a failed save keep the app open. New preserves
//! the dirty document in its own tab. #144 adds the
//! OS quit (macOS Cmd+Q / app-menu Quit) routed through the same guard.
//! Provenance: our own tests, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.

use super::*;
fn temp_project(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-unsaved-{tag}-{}.camproj", std::process::id()))
}

fn quit(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.pending.push_back(CommandKind::Quit);
    h.run();
}

#[test]
fn close_over_unsaved_changes_prompts_and_does_not_exit() {
    let mut harness = shell_harness();
    assert!(harness.state().state.history.is_dirty(), "the seed is unsaved work");
    assert_eq!(harness.state().state.window_title(), "*CamCraft - Untitled");

    quit(&mut harness);
    assert!(!harness.state().state.request_quit, "a dirty close must not exit");
    assert!(harness.state().state.unsaved_prompt.is_some(), "the close is held");
    harness.get_by_label("Unsaved changes");

    // Cancel: the prompt closes, the document and the app stay.
    harness.get_by_label("Cancel").click();
    harness.run();
    let st = &harness.state().state;
    assert!(st.unsaved_prompt.is_none() && !st.request_quit, "Cancel keeps the app open");
    assert!(model::find_by_name(&st.world, "Contour1").is_some(), "Cancel kept the document");
    assert!(harness.query_by_label("Unsaved changes").is_none(), "the prompt closed");

    // Don't Save: the held close goes through.
    quit(&mut harness);
    harness.get_by_label("Don't Save").click();
    harness.run();
    assert!(harness.state().state.request_quit, "Don't Save quits");
}

#[test]
fn save_from_the_prompt_saves_then_quits_and_a_failed_save_stays_open() {
    let mut harness = shell_harness();
    let path = temp_project("save");
    // A failed save first: `path` is not created yet, so a file under it
    // cannot be written.
    harness.state_mut().state.project_path = Some(path.join("nested.camproj"));
    quit(&mut harness);
    let prompt_top = harness.get_by_label("Unsaved changes").rect().top();
    harness
        .get_all_by_role_and_label(egui::accesskit::Role::Button, "Save")
        .find(|n| n.rect().top() > prompt_top)
        .expect("Unsaved changes Save button")
        .click();
    harness.run();
    let st = &harness.state().state;
    assert!(!st.request_quit, "a failed save must keep the app open");
    assert!(st.status.starts_with("save failed"), "status: {}", *st.status);
    assert!(st.issues_view.reasons.get("Save").is_some_and(|r| r.contains("does not exist")) && st.area_reason_off_bar("Save"), "the reason text is in the Issues store: {:?}", st.issues_view.reasons);
    assert!(st.history.is_dirty(), "nothing was saved");

    harness.state_mut().state.project_path = Some(path.clone());
    quit(&mut harness);
    let prompt_top = harness.get_by_label("Unsaved changes").rect().top();
    harness
        .get_all_by_role_and_label(egui::accesskit::Role::Button, "Save")
        .find(|n| n.rect().top() > prompt_top)
        .expect("Unsaved changes Save button")
        .click();
    harness.run();
    let st = &harness.state().state;
    let written = path.exists();
    let _ = std::fs::remove_file(&path);
    assert!(written, "Save wrote the project");
    assert!(!st.history.is_dirty(), "the saved document is clean");
    assert!(st.request_quit, "after the save the close goes through");
}

#[test]
fn new_over_unsaved_changes_opens_a_tab_and_keeps_the_old_document() {
    let mut harness = shell_harness();
    let old = harness.state().state.document_id();
    harness.state_mut().state.pending.push_back(CommandKind::NewDocument);
    harness.run();
    let st = &harness.state().state;
    assert!(model::find_by_name(&st.world, "Contour1").is_none(), "the new tab is blank");
    assert!(st.unsaved_prompt.is_none(), "New does not ask to discard a document");
    assert_eq!(st.status, "new document");
    assert!(!st.history.is_dirty());
    assert_eq!(st.window_title(), "CamCraft - Untitled");
    assert_eq!(st.document_count(), 2);
    assert!(
        st.document_summaries()
            .iter()
            .any(|document| document.id == old && document.dirty),
        "the old dirty project stays parked"
    );
    harness.state_mut().state.activate_document(old);
    harness.run();
    assert!(
        model::find_by_name(&harness.state().state.world, "Contour1").is_some(),
        "switching back restores the old World"
    );
}

#[test]
fn undo_back_to_the_saved_point_clears_the_mark() {
    let mut harness = shell_harness();
    let path = temp_project("undo");
    harness.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    harness.run();
    let _ = std::fs::remove_file(&path);
    let saved_title = format!("CamCraft - {}", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
    assert_eq!(harness.state().state.window_title(), saved_title);
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run();
    assert_eq!(harness.state().state.window_title(), format!("*{saved_title}"));
    harness.state_mut().state.pending.push_back(CommandKind::Redo);
    harness.run();
    assert_eq!(harness.state().state.window_title(), saved_title);
}

/// #144: an OS quit (macOS Cmd+Q, the app menu's or the Dock's Quit, a
/// logout) is held by the terminate hook and routed as the same guarded
/// Quit, so unsaved work raises the prompt instead of ending the process.
/// The only test that touches the hook's process-wide flag.
#[test]
fn os_quit_request_over_unsaved_changes_prompts_once() {
    use crate::egui_app::os_quit;
    let mut harness = shell_harness();
    assert!(!os_quit::route_pending(&mut harness.state_mut().state), "nothing asked, nothing queued");

    os_quit::request();
    assert!(os_quit::route_pending(&mut harness.state_mut().state), "the request is routed");
    assert!(!os_quit::route_pending(&mut harness.state_mut().state), "a request is taken once");
    harness.run();
    let st = &harness.state().state;
    assert!(!st.request_quit, "a dirty OS quit must not exit");
    assert!(st.unsaved_prompt.is_some(), "the quit is held for the answer");
    harness.get_by_label("Unsaved changes");

    harness.get_by_label("Don't Save").click();
    harness.run();
    assert!(harness.state().state.request_quit, "Don't Save quits");
}

#[test]
fn unsaved_prompt_save_is_primary_enter_answers_nothing_and_escape_cancels() {
    let mut harness = shell_harness();
    let path = temp_project("enter-save");
    let _ = std::fs::remove_file(&path);
    harness.state_mut().state.project_path = Some(path.clone());

    quit(&mut harness);
    let prompt_top = harness.get_by_label("Unsaved changes").rect().top();
    let save_rect = harness
        .get_all_by_role_and_label(egui::accesskit::Role::Button, "Save")
        .find(|n| n.rect().top() > prompt_top)
        .expect("Unsaved changes Save button")
        .rect();
    let t = crate::egui_app::theme::current();
    assert!(
        super::guided_setup::filled_under(&harness, save_rect, t.accent),
        "Save wears the accent fill"
    );

    // Esc cancels the prompt and keeps the document open.
    harness.key_press(egui::Key::Escape);
    harness.run();
    let st = &harness.state().state;
    assert!(st.unsaved_prompt.is_none() && !st.request_quit, "Esc cancels");
    assert!(harness.query_by_label("Unsaved changes").is_none(), "prompt closed on Esc");

    // #6176: Enter answers nothing - a decision prompt has no default.
    quit(&mut harness);
    harness.key_press(egui::Key::Enter);
    harness.run();
    let st = &harness.state().state;
    assert!(!path.exists(), "Enter writes no project");
    assert!(st.unsaved_prompt.is_some() && !st.request_quit, "Enter leaves the question open");
    assert!(st.history.is_dirty(), "the document stays unsaved");

    // A click on Save still saves and completes the held quit.
    harness
        .get_all_by_role_and_label(egui::accesskit::Role::Button, "Save")
        .find(|n| n.rect().top() > prompt_top)
        .expect("Unsaved changes Save button")
        .click();
    harness.run();
    let st = &harness.state().state;
    let written = path.exists();
    let _ = std::fs::remove_file(&path);
    assert!(written, "Save writes the project");
    assert!(!st.history.is_dirty(), "saved document is clean");
    assert!(st.request_quit, "held quit completes after Save");
}
