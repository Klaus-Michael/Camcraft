//! #4334 (U8 of #3663): the frame of the tool library window - one header
//! (the way back, the name, the Cutting tools | Holders tabs, the close
//! button) and one footer on every page (the hint; Close on a list page;
//! Duplicate, Cancel and Apply on the tool editor; #4340: Duplicate copies
//! the tool). The tests assert the
//! labels, the roles and the enabled state, and what each button does.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::tool_library_editor::{H, click_window_button, draft, library_window, open_in_window, tool};
use super::*;
use crate::egui_app::tool_library_dialog::frame::{self, Face};
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, TITLE, TOOLS_PAGE, holder_view};
use crate::state::{LibraryPage, ToolSource};

/// #5958: the kit title row's close and the footer's Close share
/// SolidCraft's word "Close". The title row is the window's top band.
const TITLE_BAND: f32 = 48.0;

fn in_title_row(top: f32, r: egui::Rect) -> bool {
    r.center().y < top + TITLE_BAND
}

/// The window's button `label` under the kit title row (the header row,
/// the page or the footer), if it shows one, with its enabled state.
fn button(h: &H, label: &str) -> Option<bool> {
    let win = library_window(h);
    let top = win.rect().top();
    win.query_all_by_role_and_label(Role::Button, label)
        .find(|n| !in_title_row(top, n.rect()))
        .map(|n| !n.accesskit_node().is_disabled())
}

/// The kit title row's close button, if it shows one, with its enabled state.
fn title_close(h: &H) -> Option<bool> {
    let win = library_window(h);
    let top = win.rect().top();
    win.query_all_by_role_and_label(Role::Button, frame::CLOSE_WINDOW)
        .find(|n| in_title_row(top, n.rect()))
        .map(|n| !n.accesskit_node().is_disabled())
}

/// Click the title row's close (`title`) or the footer's Close.
fn click_close(h: &mut H, title: bool) {
    {
        let win = library_window(h);
        let top = win.rect().top();
        let label = if title { frame::CLOSE_WINDOW } else { frame::CLOSE };
        let Some(node) = win.query_all_by_role_and_label(Role::Button, label).find(|n| in_title_row(top, n.rect()) == title) else {
            panic!("no {label:?} button (title row: {title})");
        };
        node.click();
    }
    h.run_steps(3);
}

fn has(h: &H, label: &str) -> bool {
    library_window(h).query_all_by_label(label).next().is_some()
}

fn first_tool(h: &H) -> String {
    h.state().state.tool_names().into_iter().next().unwrap_or_else(|| panic!("the seeded document has a tool"))
}

/// A list page: the title and the two tabs head it; the footer has the
/// hint and an enabled Close, and none of the editor's buttons. Close
/// closes the window and queues nothing.
#[test]
fn the_tool_list_has_the_header_and_the_close_footer() {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(3);
    assert!(has(&h, TITLE), "the header names the window");
    assert!(has(&h, TOOLS_PAGE) && has(&h, HOLDERS_PAGE), "the header has the two tabs");
    assert_eq!(title_close(&h), Some(true), "the title row has its close button");
    assert_eq!(button(&h, frame::BACK), None, "a list page has no way back");
    assert!(has(&h, frame::HINT_TOOLS), "the footer gives the hint");
    assert_eq!(button(&h, frame::CLOSE), Some(true), "the footer has Close");
    for label in [frame::APPLY, frame::CANCEL, frame::DUPLICATE] {
        assert_eq!(button(&h, label), None, "a list page has no {label:?}");
    }
    let done = h.state().state.history.done_len();
    click_close(&mut h, false);
    assert!(h.state().state.tool_library.is_none(), "Close closes the window");
    assert_eq!(h.state().state.history.done_len(), done, "Close is view state: no command");
}

/// The tool editor: the way back and the tool's name head the window; the
/// footer has Duplicate (#4340: enabled), Cancel and Apply, and no Close.
#[test]
fn the_tool_editor_has_the_back_button_and_the_apply_footer() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    assert_eq!(button(&h, frame::BACK), Some(true), "the header has the way back");
    assert!(has(&h, &name), "the header names the tool");
    assert!(has(&h, TOOLS_PAGE) && has(&h, HOLDERS_PAGE), "the tabs stay in the header");
    assert!(has(&h, frame::HINT_APPLY), "the footer says that Apply is one undo step");
    assert_eq!(button(&h, frame::APPLY), Some(true), "Apply is enabled");
    assert_eq!(button(&h, frame::CANCEL), Some(true), "Cancel is enabled");
    assert_eq!(button(&h, frame::DUPLICATE), Some(true), "Duplicate is enabled");
    assert_eq!(button(&h, frame::CLOSE), None, "an editor page has no Close in its footer");
    assert_eq!(title_close(&h), Some(true), "the title row still closes the window");
}

/// #4340: Duplicate copies the open tool (with its holder body and stack)
/// as one undo step and opens the copy in the editor; one undo removes it.
#[test]
fn duplicate_opens_the_copy_and_is_one_undo_step() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, frame::DUPLICATE);
    h.run_steps(2);
    let copy = format!("{name} (2)");
    assert_eq!(h.state().state.history.done_len(), done + 1, "Duplicate is one undo step");
    let open = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    assert_eq!(open.as_deref(), Some(copy.as_str()), "the window opens the copy");
    assert_eq!(tool(&h, &copy), tool(&h, &name), "the copy has the definition of the tool");
    let body = |n: &str| {
        let w = &h.state().state.world;
        camcraft_app::model::find_by_name(w, n).and_then(|e| camcraft_app::tool_body::body_of(w, &e)).map(|b| format!("{b:?}"))
    };
    assert_eq!(body(&copy), body(&name), "the copy has the holder body of the tool");
    h.state_mut().state.pending.push_back(crate::state::CommandKind::Undo);
    h.run_steps(3);
    assert!(!h.state().state.tool_names().contains(&copy), "one undo removes the copy");
}

/// #4340: a draft with unapplied edits disables Duplicate (the copy would
/// not carry them); a click does nothing and the draft stays. After Apply
/// the draft is the tool again, and Duplicate is enabled.
#[test]
fn a_dirty_draft_disables_duplicate_until_apply() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    let before = tool(&h, &name);
    let done = h.state().state.history.done_len();
    let changed = before.diameter + 0.5;
    draft(&mut h).diameter = changed;
    h.run_steps(2);
    assert!(h.state().state.library_draft_changed(), "the draft has unapplied edits");
    assert_eq!(button(&h, frame::DUPLICATE), Some(false), "a dirty draft disables Duplicate");
    click_window_button(&mut h, frame::DUPLICATE);
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), done, "a disabled Duplicate queues no command");
    let open = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    assert_eq!(open.as_deref(), Some(name.as_str()), "the editor keeps the tool open");
    assert!((draft(&mut h).diameter - changed).abs() < 1e-12, "the draft is untouched");
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done + 1, "Apply is one undo step");
    assert!(!h.state().state.library_draft_changed(), "after Apply the draft is the tool");
    assert_eq!(button(&h, frame::DUPLICATE), Some(true), "after Apply Duplicate is enabled");
}

/// Cancel drops the unapplied draft (#8275: after its named Discard) and
/// goes back to the list: no command lands and the tool keeps its numbers.
/// Apply stays one undo step.
#[test]
fn cancel_drops_the_draft_and_apply_stays_one_undo_step() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    let before = tool(&h, &name);
    let done = h.state().state.history.done_len();
    draft(&mut h).diameter = before.diameter + 0.5;
    h.run_steps(2);
    click_window_button(&mut h, frame::CANCEL);
    h.get_by_label(&format!("Discard {name}")).click();
    h.run_steps(3);
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()), None, "Cancel goes back to the list");
    assert_eq!(h.state().state.history.done_len(), done, "Cancel queues no command");
    assert!((tool(&h, &name).diameter - before.diameter).abs() < 1e-12, "the tool keeps its diameter");
    open_in_window(&mut h, &name);
    draft(&mut h).diameter = before.diameter + 0.5;
    h.run_steps(2);
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), done + 1, "Apply is one undo step");
    assert!((tool(&h, &name).diameter - (before.diameter + 0.5)).abs() < 1e-9, "Apply lands the draft");
    h.state_mut().state.pending.push_back(crate::state::CommandKind::Undo);
    h.run_steps(3);
    assert!((tool(&h, &name).diameter - before.diameter).abs() < 1e-12, "one undo restores the tool");
}

/// The header's way back leaves the tool editor and the holder view for
/// their lists; the header's close button closes the window from an editor.
#[test]
fn back_leaves_each_editor_and_the_header_closes_the_window() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    click_window_button(&mut h, frame::BACK);
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()), None, "back closes the tool editor");
    click_window_button(&mut h, HOLDERS_PAGE);
    super::tool_library_holders_ui::filter_to_holder(&mut h);
    click_window_button(&mut h, super::tool_library_mockup::HOLDER);
    assert!(has(&h, frame::HINT_HOLDER), "the holder view gives its hint");
    assert_eq!(button(&h, frame::CLOSE), Some(true), "the read-only holder view keeps Close");
    click_window_button(&mut h, holder_view::BACK);
    let open = h.state().state.tool_library.as_ref().map(|v| v.holders.open.clone());
    assert_eq!(open, Some(None), "back closes the holder view");
    open_in_window(&mut h, &name);
    click_close(&mut h, true);
    assert!(h.state().state.tool_library.is_none(), "the header's button closes the window");
}

/// Each face has its hint, and only an editor (or the holder view) offers
/// the way back.
#[test]
fn each_face_has_its_hint() {
    let faces = [
        (Face::List(LibraryPage::Tools, ToolSource::Document), frame::HINT_TOOLS, false),
        (Face::List(LibraryPage::Tools, ToolSource::Catalog), frame::HINT_CATALOG, false),
        (Face::List(LibraryPage::Tools, ToolSource::Library), frame::HINT_LIBRARY, false),
        (Face::List(LibraryPage::Holders, ToolSource::Document), frame::HINT_HOLDERS, false),
        (Face::Holder("BT40 ER32".into()), frame::HINT_HOLDER, true),
        (
            Face::Tool { name: "EM".into(), kind: camcraft_app::tools::ToolKind::EndMill, number: 1 },
            frame::HINT_APPLY,
            true,
        ),
        (Face::Component("holder".into()), frame::HINT_COMPONENT, true),
        (Face::UserHolder { name: "BT40 ER32".into(), users: 0 }, frame::HINT_USER_HOLDER, true),
    ];
    for (face, hint, back) in faces {
        assert_eq!(frame::hint(&face), hint, "{face:?}");
        assert_eq!(face.has_back(), back, "{face:?}");
    }
}

/// The header and the footer are named frame pieces: each frame of the open
/// window records one `frame_cost` span for each (crates/ui/AGENTS.md
/// "Frame cost").
#[test]
fn the_header_and_the_footer_name_their_frame_cost() {
    let mut h = shell_harness();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(3);
    let ((), costs) = crate::frame_cost::record(|| {
        for _ in 0..4 {
            h.step();
        }
    });
    for name in [frame::HEADER_SPAN, frame::FOOTER_SPAN] {
        let calls = costs.iter().find(|c| c.name == name).map_or(0, |c| c.count);
        assert!(calls >= 4, "each frame records {name} ({calls} calls in 4 frames): {costs:?}");
    }
}

/// #5958: on a small screen (1280 x 600) the kit card stays on the screen
/// and the editor's footer buttons stay in the window with a live pointer
/// target (the footer row is clipped to the kit's left slot). The page's
/// height follows the screen and has its floor.
#[test]
fn a_small_screen_keeps_the_card_and_the_footer_buttons_reachable() {
    use crate::egui_app::tool_library_dialog::page_height;
    assert!((page_height(720.0) - 470.0).abs() < 0.01, "70 % of 720 less the footer row");
    assert!((page_height(400.0) - 286.0).abs() < 0.01, "the floor of 320 less the footer row");
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 600.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    let name = first_tool(&h);
    open_in_window(&mut h, &name);
    let win = library_window(&h).rect();
    let screen = h.ctx.content_rect();
    assert!(screen.contains_rect(win), "the card {win:?} stays on the screen {screen:?}");
    let live = h.ctx.interactive_rects_last_pass();
    for label in [frame::APPLY, frame::CANCEL, frame::DUPLICATE] {
        let r = library_window(&h).get_by_role_and_label(Role::Button, label).rect();
        assert!(win.contains_rect(r), "{label} {r:?} stays in the card {win:?}");
        assert!(live.iter().any(|hit| hit.contains(r.center())), "{label} {r:?} has a live pointer target");
    }
}
