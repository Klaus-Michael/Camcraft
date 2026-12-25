//! #4506: the tool editor's Duplicate is disabled while the holder, the
//! body or the component stack draft holds unapplied edits (as for the
//! form, #4340), says which draft in its hover text, queues nothing on a
//! click and keeps the draft; after the draft's own Apply it is enabled.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::tool_library_assembly::{apply_holder, body, holder, open_body, pick, tall_window, window};
use super::tool_library_components::{A, INSERT, done, lib_dir, shell, shop};
use super::tool_library_editor::{H, click_window_button, library_window, open_in_window};
use super::*;
use crate::egui_app::tool_library_dialog::frame::DUPLICATE;
use crate::egui_app::tool_library_dialog::stack;

const TOOL: &str = "EM-0600-4FL";

/// The enabled state of the window's Duplicate button.
fn duplicate_enabled(h: &H) -> bool {
    library_window(h)
        .query_all_by_role_and_label(Role::Button, DUPLICATE)
        .next()
        .map(|n| !n.accesskit_node().is_disabled())
        .unwrap_or_else(|| panic!("the editor shows Duplicate"))
}

/// A click on the disabled Duplicate queues no command and the editor stays.
fn click_disabled_duplicate(h: &mut H, open: &str) {
    let before = done(h);
    click_window_button(h, DUPLICATE);
    h.run_steps(2);
    assert_eq!(done(h), before, "a disabled Duplicate queues no command");
    let now = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    assert_eq!(now.as_deref(), Some(open), "the editor keeps the tool open");
}

fn drafts(h: &H) -> Vec<&'static str> {
    h.state().state.unapplied_drafts()
}

/// An unapplied holder pick disables Duplicate and keeps the pick; Apply
/// holder enables it again.
#[test]
fn an_unapplied_holder_draft_disables_duplicate() {
    let mut h = window();
    assert!(duplicate_enabled(&h), "a clean editor allows Duplicate");
    pick(&mut h, "BT30 ER20");
    assert!(!duplicate_enabled(&h), "a holder pick disables Duplicate");
    assert_eq!(drafts(&h).len(), 1, "one draft is named: {:?}", drafts(&h));
    assert!(drafts(&h)[0].contains("holder"), "the hover text names the holder: {:?}", drafts(&h));
    click_disabled_duplicate(&mut h, TOOL);
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the pick is kept");
    apply_holder(&mut h);
    assert!(drafts(&h).is_empty(), "after Apply holder the draft is the tool: {:?}", drafts(&h));
    assert!(duplicate_enabled(&h), "after Apply holder Duplicate is enabled");
}

/// A drawn (Custom) holder outline that is not applied disables Duplicate.
#[test]
fn an_unapplied_custom_outline_disables_duplicate() {
    let mut h = window();
    h.state_mut().state.with_library_draft(|st, _| st.set_profile_custom(true));
    h.run_steps(2);
    assert!(!duplicate_enabled(&h), "a Custom flip that is not applied disables Duplicate");
    assert!(drafts(&h).iter().any(|d| d.contains("holder")), "{:?}", drafts(&h));
    click_disabled_duplicate(&mut h, TOOL);
    assert!(holder(&mut h).custom, "the Custom draft is kept");
    h.state_mut().state.with_library_draft(|st, _| st.queue_apply_tool_profile());
    h.run_steps(3);
    assert!(drafts(&h).is_empty(), "after Apply profile the draft is the tool: {:?}", drafts(&h));
    assert!(duplicate_enabled(&h), "after Apply profile Duplicate is enabled");
}

/// Cancel drops an unapplied holder draft (#8275: after its named
/// Discard): the editor opened again on the tool has no unapplied draft
/// and Duplicate is enabled.
#[test]
fn cancel_drops_the_draft_and_duplicate_is_enabled_again() {
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    assert!(!duplicate_enabled(&h), "a holder pick disables Duplicate");
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::CANCEL);
    h.get_by_label(&format!("Discard {TOOL}")).click();
    h.run_steps(3);
    open_in_window(&mut h, TOOL);
    assert!(drafts(&h).is_empty(), "after Cancel no draft is unapplied: {:?}", drafts(&h));
    assert!(duplicate_enabled(&h), "after Cancel Duplicate is enabled");
}

/// An imported body that is not applied disables Duplicate and stays in
/// the draft; Apply body enables it again.
#[test]
fn an_unapplied_body_draft_disables_duplicate() {
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let path = super::tool_body::temp_stl("drafts4506");
    super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    h.run_steps(2);
    assert!(!duplicate_enabled(&h), "an unapplied body import disables Duplicate");
    assert!(drafts(&h)[0].contains("body"), "the hover text names the body: {:?}", drafts(&h));
    click_disabled_duplicate(&mut h, TOOL);
    assert_eq!(body(&mut h).source, "holder.stl", "the import is kept");
    click_window_button(&mut h, "Apply body");
    h.run_steps(2);
    assert!(drafts(&h).is_empty(), "after Apply body the draft is the tool: {:?}", drafts(&h));
    assert!(duplicate_enabled(&h), "after Apply body Duplicate is enabled");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// A component stack that is not applied disables Duplicate and stays;
/// Apply stack enables it again.
#[test]
fn an_unapplied_stack_draft_disables_duplicate() {
    let dir = lib_dir("drafts4506");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    assert!(duplicate_enabled(&h), "a clean stack allows Duplicate");
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in ["bt40-cyl20", "fly-25", INSERT] {
        let offer = stack::candidates(&links, &table);
        let Some((_, link)) = offer.iter().find(|(_, l)| l.component == want) else {
            panic!("{want} is offered: {offer:?}");
        };
        links.push(link.clone());
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(crate::state::StackDraft { tool: A.to_owned(), synced: doc, links: links.clone() });
    }
    h.run_steps(2);
    assert!(!duplicate_enabled(&h), "an unapplied stack disables Duplicate");
    assert!(drafts(&h)[0].contains("stack"), "the hover text names the stack: {:?}", drafts(&h));
    click_disabled_duplicate(&mut h, A);
    let kept = h.state().state.tool_library.as_ref().and_then(|v| v.stack.as_ref()).map(|s| s.links.clone());
    assert_eq!(kept.as_ref(), Some(&links), "the stack draft is kept");
    click_window_button(&mut h, stack::APPLY);
    assert!(drafts(&h).is_empty(), "after Apply stack the draft is the tool: {:?}", drafts(&h));
    assert!(duplicate_enabled(&h), "after Apply stack Duplicate is enabled");
}
