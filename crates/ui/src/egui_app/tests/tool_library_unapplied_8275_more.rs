//! #8275 (pre-review of #8307): the footer Apply of a lathe body leaves no
//! draft unapplied; a drawn outline lands too; an emptied stack lands as
//! Detach; two drafts that each replace the holder body are refused by name
//! and nothing lands; the rail refuses over a holder draft; and the door
//! from Properties asks before it opens another tool over unapplied drafts.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_summary, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::super::tool_library_assembly::{body, holder, open_body, pick, reference, tall_window, window};
use super::super::tool_library_components::{A, INSERT, done, lib_dir, shell, shop};
use super::super::tool_library_editor::{H, click_window_button, library_window, open_in_window, two_tools};
use super::super::*;
use super::{TOOL, asking, discard, keep_editing, open_tool};
use crate::egui_app::tool_library_dialog::frame::{APPLY, CANCEL};
use crate::egui_app::tool_library_dialog::stack;

const LATHE: &str = "TN-1600-0R8";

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

fn asks_about(h: &H, name: &str) -> bool {
    h.query_by_label(&format!("Discard {name}")).is_some()
}

/// The stack draft of tool A: the links of `wants`, in order.
fn draft_stack(h: &mut H, wants: &[&str]) -> Vec<AssemblyLink> {
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in wants {
        let offer = stack::candidates(&links, &table);
        let Some((_, link)) = offer.iter().find(|(_, l)| l.component == *want) else {
            panic!("{want} is offered: {offer:?}");
        };
        links.push(link.clone());
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(crate::state::StackDraft { tool: A.to_owned(), synced: doc, links: links.clone() });
    }
    h.run_steps(2);
    links
}

/// SF-1: a lathe body lands on the footer's Apply as one undo step, and
/// is then not unapplied: Cancel goes back to the list without a question.
#[test]
fn a_lathe_body_from_the_footer_is_applied() {
    let mut h = shell_harness();
    h.run();
    rack(&mut h.state_mut().state, &[LATHE]);
    h.run();
    open_in_window(&mut h, LATHE);
    let step = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/lathe_holder_offset.step");
    h.state_mut().state.with_library_draft(|st, _| st.import_tool_body_from(&step));
    h.run_steps(3);
    assert_eq!(drafts(&h), ["the body (Apply body)"], "the import is a draft");
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(6);
    let b = landed(&h, LATHE);
    assert!(
        b.as_ref().is_some_and(|b| matches!(b.frame, camcraft_app::tool_body::BodyFrame::Lathe { .. })),
        "the lathe body landed; status: {}",
        h.state().state.status
    );
    assert_eq!(done(&h), before + 1, "one undo step");
    assert!(drafts(&h).is_empty(), "the applied lathe body is not unapplied: {:?}", drafts(&h));
    click_window_button(&mut h, CANCEL);
    assert!(!asks_about(&h, LATHE), "Cancel asks nothing after the Apply");
    assert_eq!(open_tool(&h), None, "Cancel went back to the list");
}

/// The footer's Apply lands a drawn (Custom) holder outline: the same
/// `SetToolProfile` as Apply profile, one undo step.
#[test]
fn the_footer_apply_writes_a_custom_outline() {
    let mut h = window();
    h.state_mut().state.with_library_draft(|st, _| st.set_profile_custom(true));
    h.run_steps(2);
    assert!(drafts(&h).iter().any(|d| d.contains("holder")), "{:?}", drafts(&h));
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert!(landed(&h, TOOL).is_some_and(|b| b.spun.is_some()), "the drawn outline landed; status: {}", h.state().state.status);
    assert_eq!(done(&h), before + 1, "one undo step");
    assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
}

/// A stack draft emptied of every link lands as Detach on the footer's
/// Apply, so it is applied after it and Cancel asks nothing.
#[test]
fn an_emptied_stack_lands_as_detach() {
    let dir = lib_dir("unapplied8275e");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    assert!(stored_stack(&h, A).is_some_and(|s| !s.is_empty()), "the tool has a stack");
    draft_stack(&mut h, &[]);
    assert_eq!(drafts(&h), ["the component stack (Apply stack)"]);
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!(stored_stack(&h, A), None, "the stack was detached; status: {}", h.state().state.status);
    assert_eq!(done(&h), before + 1, "one undo step");
    assert!(drafts(&h).is_empty(), "{:?}", drafts(&h));
    click_window_button(&mut h, CANCEL);
    assert!(!asks_about(&h, A), "Cancel asks nothing after the Apply");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SF-2: a holder pick and a stack draft each replace the holder body, so
/// the footer refuses them by name: nothing lands, both drafts stay. (Holder
/// first, the stack wiped the pick; holder last, the tool left its stack.)
#[test]
fn a_holder_and_a_stack_are_refused_together() {
    let dir = lib_dir("unapplied8275c");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    draft_stack(&mut h, &["bt40-cyl20", "fly-25", INSERT]);
    pick(&mut h, "BT40 ER32");
    assert_eq!(drafts(&h).len(), 2, "{:?}", drafts(&h));
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    let status = h.state().state.status.clone();
    assert!(status.contains("the holder") && status.contains("the component stack"), "the refusal names both: {status}");
    assert_eq!(done(&h), before, "nothing landed");
    assert_eq!((reference(&h, A), stored_stack(&h, A)), (None, None), "neither the holder nor the stack is the tool's");
    assert_eq!(drafts(&h).len(), 2, "both drafts stay: {:?}", drafts(&h));
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT40 ER32"), "the pick is kept");
    // One alone lands, with nothing replaced after it.
    h.state_mut().state.with_library_draft(|st, _| st.queue_apply_tool_holder());
    h.run_steps(3);
    assert_eq!(reference(&h, A).map(|r| r.entry), Some("BT40 ER32".to_owned()), "Apply holder lands the pick");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SF-2: a holder pick and an imported body are refused together too.
#[test]
fn a_holder_and_a_body_are_refused_together() {
    let mut h = tall_window(TOOL);
    open_body(&mut h);
    let path = super::super::tool_body::temp_stl("unapplied8275b");
    super::super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    pick(&mut h, "BT30 ER20");
    assert_eq!(drafts(&h).len(), 2, "{:?}", drafts(&h));
    let before = done(&h);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    let status = h.state().state.status.clone();
    assert!(status.contains("the holder") && status.contains("the body"), "the refusal names both: {status}");
    assert_eq!(done(&h), before, "nothing landed");
    assert!(landed(&h, TOOL).is_none(), "the tool has no body");
    assert_eq!(body(&mut h).source, "holder.stl", "the import is kept");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// The rail refuses to open another tool while a holder draft (not the
/// form) holds edits, and names it; the pick stays.
#[test]
fn the_rail_refuses_over_a_holder_draft() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    pick(&mut h, "BT30 ER20");
    library_window(&h).get_by_role_and_label(Role::Button, &other).click();
    h.run_steps(3);
    assert_eq!(open_tool(&h).as_deref(), Some(TOOL), "the editor stays on {TOOL}");
    assert!(h.state().state.status.contains("unapplied changes in the holder"), "status: {}", h.state().state.status);
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the pick is kept");
}

/// SF-3: Properties' door to the library asks before it opens another tool
/// over a holder draft; Keep editing keeps it, Discard opens the other
/// tool. The door to the same tool keeps the draft without a question.
#[test]
fn the_properties_door_asks_before_it_drops_a_holder() {
    let mut h = window();
    let (a, b) = two_tools(&mut h);
    let other = if a == TOOL { b } else { a };
    pick(&mut h, "BT30 ER20");
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, TOOL, None);
    h.run_steps(3);
    assert!(!asking(&h), "the same tool does not ask");
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the same tool keeps the pick");
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None);
    h.run_steps(3);
    assert!(asking(&h), "another tool asks while the holder is not applied");
    assert_eq!(open_tool(&h).as_deref(), Some(TOOL), "the editor stays while it asks");
    keep_editing(&mut h);
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "Keep editing keeps the pick");
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None);
    h.run_steps(3);
    discard(&mut h);
    assert_eq!(open_tool(&h), Some(other), "Discard opens the other tool");
    assert_eq!(reference(&h, TOOL), None, "nothing was stored");
}
