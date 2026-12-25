//! #7697: the tool library window's Delete is a document tool's one delete
//! door now that the Browser lists no tools. The button asks first through
//! the kit decision prompt (`kit_prompt`); its confirm names the tool and
//! queues the very `CommandKind::DeleteTool` that Properties' page queues -
//! one undo step, and an operation that uses the tool says "blocked" until
//! the delete is undone. A question about a name the document does not own
//! drops without a delete.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::kit_prompt,
//! ui::egui_app::tool_settings, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::tool_library_editor::{H, click_window_button, library_window, open_in_window};
use super::*;
use crate::egui_app::tool_library_dialog::frame::DELETE;

const TOOL: &str = "EM-0600-4FL";
/// The prompt's confirm: `kit_prompt::named("Delete", [tool])`.
const CONFIRM: &str = "Delete EM-0600-4FL";

fn exists(h: &H, name: &str) -> bool {
    model::find_by_name(&h.state().state.world, name).is_some()
}

/// The window on the seeded tool with its Delete clicked once.
fn clicked() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    open_in_window(&mut h, TOOL);
    click_window_button(&mut h, DELETE);
    h
}

fn queued(h: &H) -> bool {
    h.state().state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_)))
}

fn asking(h: &H) -> bool {
    h.query_by_label(CONFIRM).is_some()
}

fn key(h: &mut H, k: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn one_click_asks_and_deletes_nothing() {
    let h = clicked();
    assert!(exists(&h, TOOL), "one click deleted the tool");
    assert!(asking(&h), "the click opens the prompt, whose confirm names the tool");
    assert!(!queued(&h), "the question queues no command");
    assert_eq!(
        h.state().state.tool_library.as_ref().and_then(|v| v.tool_delete_ask.as_deref()),
        Some(TOOL),
        "the window knows which tool it asks about"
    );
}

#[test]
fn cancel_keeps_the_tool_and_the_window() {
    let mut h = clicked();
    h.get_all_by_label("Cancel").last().expect("the prompt's Cancel").click();
    h.run_steps(3);
    assert!(!asking(&h) && exists(&h, TOOL));
    assert!(h.state().state.tool_library.is_some(), "the window stays open");
    assert!(library_window(&h).query_by_role_and_label(Role::Button, DELETE).is_some(), "the editor is still there");
}

#[test]
fn the_named_confirm_deletes_in_one_undo_step() {
    let mut h = clicked();
    h.get_by_label(CONFIRM).click();
    h.run_steps(3);
    assert!(!exists(&h, TOOL), "the confirm deleted the tool");
    assert!(!asking(&h), "the question closed");
    assert!(h.state().state.tool_library.is_some(), "the window stays open on its list");
    assert!(
        h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none(),
        "the editor closed with its tool"
    );

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(exists(&h, TOOL), "undo restores the tool with every record");
}

#[test]
fn enter_answers_the_prompt_nothing() {
    let mut h = clicked();
    key(&mut h, egui::Key::Enter);
    assert!(exists(&h, TOOL), "Enter deleted the tool");
    assert!(asking(&h), "Enter answers nothing");
}

#[test]
fn escape_drops_only_the_question() {
    let mut h = clicked();
    key(&mut h, egui::Key::Escape);
    assert!(!asking(&h), "Escape drops the question");
    assert!(exists(&h, TOOL));
    assert!(h.state().state.tool_library.is_some(), "the window stays open");
    assert!(library_window(&h).query_by_role_and_label(Role::Button, DELETE).is_some());
}

/// #6301: the kit order (the named confirm, then Cancel); the keys are
/// pinned by the Enter and Escape tests above.
#[test]
fn the_delete_prompt_keeps_the_kit_order() {
    use crate::egui_app::kit_prompt::pin::{assert_kit_order, prompt_rect};
    let h = clicked();
    assert_kit_order(prompt_rect(&h.ctx, "tool-library-tool-delete-prompt"), h.get_all_by_role(Role::Button), &[CONFIRM, "Cancel"]);
}

/// The document must own the name: a catalog entry, a library component or a
/// name that is gone is never asked about and never deleted.
#[test]
fn a_question_about_a_tool_the_document_does_not_own_deletes_nothing() {
    let mut h = shell_harness();
    h.run_steps(2);
    let Some((catalog, _)) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| model::find_by_name(&h.state().state.world, n).is_none())
    else {
        panic!("the catalog has a tool the document does not");
    };
    {
        let state = &mut h.state_mut().state;
        state.open_tool_library();
        state.tool_library.as_mut().expect("the window is open").tool_delete_ask = Some(catalog.to_string());
    }
    h.run_steps(3);
    let state = &h.state().state;
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))), "no delete of a name the document lacks");
    assert!(
        state.tool_library.as_ref().is_some_and(|v| v.tool_delete_ask.is_none()),
        "the question drops with its subject"
    );
    assert!(h.query_by_label(&format!("Delete {catalog}")).is_none(), "no prompt is drawn");
}

/// The delete reaches the rest of the document as Properties' delete does:
/// every operation that used the tool says "blocked" by name until undo.
#[test]
fn the_delete_blocks_the_operation_that_used_the_tool_until_undo() {
    let mut h = clicked();
    h.get_by_label(CONFIRM).click();
    h.run_steps(3);
    assert!(!exists(&h, TOOL));
    let (rows, _) = panes::browser_rows(&h.state().state);
    let row = rows.iter().find(|row| row.label == "Contour1").expect("the operation row remains");
    let st = row.state.as_ref().expect("a state word");
    assert_eq!(st.word, "blocked");
    // #5952: the reason is told in the Issues card only, not on the row.
    assert!(!st.hover.contains(TOOL), "{}", st.hover);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(exists(&h, TOOL));
    let (rows, _) = panes::browser_rows(&h.state().state);
    let row = rows.iter().find(|row| row.label == "Contour1").expect("the operation row remains");
    assert_ne!(row.state.as_ref().map(|st| st.word), Some("blocked"));
}
