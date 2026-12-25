//! #8275 (pre-review round 2 of #8307): a holder pick read before a body
//! or a stack landed is read again from the tool, so the footer cannot
//! land it over that body later; a holder and an emptied stack (Detach)
//! land together; the doors from outside the editor show the Tools page
//! and leave the tab of the tool that stays open alone.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_summary, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;

use super::super::tool_library_assembly::{body, holder, open_body, pick, reference, tall_window, window};
use super::super::tool_library_components::{A, INSERT, done, lib_dir, shell, shop};
use super::super::tool_library_editor::{H, click_window_button, two_tools};
use super::super::*;
use super::{TOOL, asking, keep_editing, open_tool};
use crate::egui_app::tool_library_dialog::frame::APPLY;
use crate::egui_app::tool_library_dialog::stack;
use crate::state::{CommandKind, ComponentAction, LibraryPage, StackDraft, ToolEditorTab};

fn landed(h: &H, name: &str) -> Option<camcraft_app::schema::ToolBody> {
    let st = &h.state().state;
    model::find_by_name(&st.world, name).and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
}

fn stored_stack(h: &H, name: &str) -> Option<Vec<AssemblyLink>> {
    let st = &h.state().state;
    model::find_by_name(&st.world, name).and_then(|e| ta::assembly_of(&st.world, &e)).map(|a| a.0)
}

fn drafts(h: &H) -> Vec<&'static str> {
    h.state().state.unapplied_drafts()
}

/// The stack draft of tool A: the links of `wants`, in order.
fn draft_stack(h: &mut H, wants: &[&str]) -> Vec<AssemblyLink> {
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in wants {
        let offer = stack::candidates(&links, &table);
        let found = offer.iter().find(|(_, l)| l.component == *want).map(|(_, l)| l.clone());
        assert!(found.is_some(), "{want} is offered: {offer:?}");
        links.extend(found);
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(StackDraft { tool: A.to_owned(), synced: doc, links: links.clone() });
    }
    h.run_steps(2);
    links
}

fn page(h: &H) -> Option<LibraryPage> {
    h.state().state.tool_library.as_ref().map(|v| v.page)
}

/// SF-A: holder pick and stack refused; the user follows the refusal and
/// applies the stack with its own button. The pick is then read again from
/// the tool (nothing unapplied), and a later footer Apply does not replace
/// the stack's holder body with the old pick.
#[test]
fn applying_the_stack_reads_the_holder_again() {
    let dir = lib_dir("unapplied8275sfa");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in(&mut h);
    let links = draft_stack(&mut h, &["bt40-cyl20", "fly-25", INSERT]);
    pick(&mut h, "BT40 ER32");
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(drafts(&h).len(), 2, "refused, both stay: {:?}", drafts(&h));
    let set = CommandKind::Component(ComponentAction::SetStack { tool: A.to_owned(), links: Some(links.clone()) });
    h.state_mut().state.pending.push_back(set);
    h.run_steps(4);
    assert_eq!(stored_stack(&h, A).as_ref(), Some(&links), "Apply stack landed; status: {}", h.state().state.status);
    assert!(drafts(&h).is_empty(), "the holder pick is read again from the tool: {:?}", drafts(&h));
    assert_ne!(holder(&mut h).library.as_deref(), Some("BT40 ER32"), "the old pick is gone");
    let facets = landed(&h, A).map(|b| b.facets);
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(done(&h), before, "the footer has nothing to land; status: {}", h.state().state.status);
    assert_eq!(reference(&h, A), None, "no holder replaced the stack's body");
    let now = landed(&h, A).map(|b| b.facets);
    assert!(facets.zip(now).is_some_and(|(a, b)| std::sync::Arc::ptr_eq(&a, &b)), "the stack's body stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SF-A: the same with an imported body and its own Apply body.
#[test]
fn applying_the_body_reads_the_holder_again() {
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let path = super::super::tool_body::temp_stl("unapplied8275sfb");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(drafts(&h).len(), 2, "refused, both stay: {:?}", drafts(&h));
    h.state_mut().state.with_library_draft(|st, _| st.queue_apply_tool_body());
    let apply = h.state_mut().state.pending.pop_back();
    assert!(matches!(apply, Some(CommandKind::SetToolBody { .. })), "Apply body queued its command: {apply:?}");
    if let Some(apply) = apply {
        h.state_mut().state.run(apply);
    }
    // Before the next draw reads the holder draft again, a pick read
    // before the body landed is not unapplied either.
    assert!(drafts(&h).is_empty(), "no frame yet: {:?}", drafts(&h));
    h.run_steps(4);
    assert_eq!(landed(&h, TOOL).map(|b| b.source), Some("holder.stl".to_owned()), "status: {}", h.state().state.status);
    assert!(drafts(&h).is_empty(), "the holder pick is read again from the tool: {:?}", drafts(&h));
    assert_eq!(holder(&mut h).library, None, "the old pick is gone");
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!(done(&h), before, "the footer has nothing to land; status: {}", h.state().state.status);
    assert_eq!(reference(&h, TOOL), None, "no holder replaced the imported body");
    assert_eq!(body(&mut h).source, "holder.stl", "the imported body stays");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// NIT-1: an emptied stack lands as Detach, which writes no body, so a
/// holder pick beside it is not refused: both land as one undo step.
#[test]
fn a_holder_and_an_emptied_stack_land_together() {
    let dir = lib_dir("unapplied8275sfc");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in(&mut h);
    assert!(stored_stack(&h, A).is_some_and(|s| !s.is_empty()), "the tool has a stack");
    draft_stack(&mut h, &[]);
    pick(&mut h, "BT40 ER32");
    assert_eq!(drafts(&h).len(), 2, "{:?}", drafts(&h));
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    let status = h.state().state.status.clone();
    assert!(!status.contains("each replace"), "not refused: {status}");
    assert_eq!(done(&h), before + 1, "one undo step; status: {status}");
    assert_eq!(reference(&h, A).map(|r| r.entry), Some("BT40 ER32".to_owned()), "the holder landed");
    assert_eq!(stored_stack(&h, A), None, "the stack was detached");
    assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
    let _ = std::fs::remove_dir_all(&dir);
}

/// NIT-2: a door from the Holders page that asks shows the Tools page
/// first, so Keep editing finds the editor and its drafts.
#[test]
fn a_door_from_the_holders_page_shows_the_tools_page() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    pick(&mut h, "BT30 ER20");
    h.state_mut().state.open_holder_in_library(Some("BT30 ER20"));
    h.run_steps(3);
    assert_eq!(page(&h), Some(LibraryPage::Holders));
    crate::egui_app::tool_library_dialog::leave_prompt::open_tool(&mut h.state_mut().state, &other);
    h.run_steps(3);
    assert_eq!(page(&h), Some(LibraryPage::Tools), "the question shows over the Tools page");
    assert!(asking(&h), "another tool asks while the holder is not applied");
    keep_editing(&mut h);
    assert_eq!(page(&h), Some(LibraryPage::Tools));
    assert_eq!(open_tool(&h).as_deref(), Some(TOOL), "Keep editing stays on {TOOL}");
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the pick is kept");
}

/// NIT-3: Properties' door to another tool, while it asks, moves neither
/// the tab nor the focus of the tool that stays open.
#[test]
fn a_door_that_asks_leaves_the_open_tab_alone() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    pick(&mut h, "BT30 ER20");
    if let Some(e) = h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        e.face.tab = ToolEditorTab::Recipes;
    }
    h.run_steps(2);
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, Some("Diameter"));
    h.run_steps(3);
    assert!(asking(&h), "another tool asks while the holder is not applied");
    let face = h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| (e.face.tab, e.focus));
    assert_eq!(face, Some((ToolEditorTab::Recipes, None)), "the open tool keeps its tab and focus");
}

fn open_in(h: &mut H) {
    super::super::tool_library_editor::open_in_window(h, A);
}
