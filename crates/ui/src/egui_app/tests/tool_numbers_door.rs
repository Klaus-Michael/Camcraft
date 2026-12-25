//! #7414: the doors to a tool's numbers. "Edit in tool library" opens the
//! tool on its Tool tab, whatever tab the window showed last; each geometry
//! row of the Properties summary has an Edit button that opens that tab
//! with the row's field in focus; the tool shape window's Profile tab says
//! where the numbers are edited and opens them.
//! Gate map: covers ui::egui_app::tool_summary, ui::egui_app::tool_settings,
//! ui::egui_app::tool_library_dialog, ui::egui_app::tool_profile_page.
//! Provenance: our own structural tests over the AccessKit tree; no vendor
//! material involved.

use egui::accesskit::Role;

use super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::tool_summary::{EDIT, EDIT_IN_LIBRARY, NUMBERS_NOTE, OPEN_TOOL_TAB};
use crate::state::ToolEditorTab;

const TOOL: &str = "EM-0600-4FL";

fn selected() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    // #7697: the Browser lists no tool rows; the context panes follow the
    // tool by name, as the row's click did.
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Tool(TOOL.into()));
    h.run_steps(3);
    h
}

/// The editor's tab, with the tool it shows.
fn open_on(h: &H) -> Option<(String, ToolEditorTab)> {
    let e = h.state().state.tool_library.as_ref()?.editor.as_ref()?;
    Some((e.draft.name.clone(), e.face.tab))
}

/// The focused node: its role and its accessible name.
fn focused(h: &H) -> Option<(Role, String)> {
    let out = std::cell::RefCell::new(None);
    let _ = h
        .query_all_by(|n| {
            if n.is_focused() {
                *out.borrow_mut() = Some((n.role(), n.label().unwrap_or_default()));
            }
            false
        })
        .count();
    out.into_inner()
}

#[test]
fn edit_in_tool_library_opens_the_tool_on_its_tool_tab_after_another_tab() {
    let mut h = selected();
    h.get_by_label(EDIT_IN_LIBRARY).click();
    h.run_steps(3);
    assert_eq!(open_on(&h), Some((TOOL.to_owned(), ToolEditorTab::Tool)), "a new window opens on the Tool tab");
    library_window(&h).get_by_label(crate::egui_app::tool_library_dialog::recipes_tab::TAB).click();
    h.run_steps(3);
    assert_eq!(open_on(&h).map(|o| o.1), Some(ToolEditorTab::Recipes), "the user left the window on Recipes");
    h.get_by_label(EDIT_IN_LIBRARY).click();
    h.run_steps(3);
    assert_eq!(open_on(&h), Some((TOOL.to_owned(), ToolEditorTab::Tool)), "the door opens the Tool tab again");
    assert!(library_window(&h).query_all_by_label("Flute length").next().is_some(), "the Tool tab shows the flute length");
}

#[test]
fn each_geometry_row_edit_opens_its_field_focused_on_the_tool_tab() {
    for label in ["Diameter", "Corner radius", "Flute length", "Shank diameter", "Shank length"] {
        let mut h = selected();
        // The window was left on Details: the row's Edit still lands on Tool.
        h.get_by_label(EDIT_IN_LIBRARY).click();
        h.run_steps(3);
        library_window(&h).get_by_label("Details").click();
        h.run_steps(3);
        h.get_by_label(&format!("{EDIT} {label}")).click();
        h.run_steps(4);
        assert_eq!(open_on(&h), Some((TOOL.to_owned(), ToolEditorTab::Tool)), "{label}: the Tool tab of the tool");
        assert_eq!(focused(&h), Some((Role::SpinButton, label.to_owned())), "{label}: its field has the focus");
        let st = &h.state().state;
        assert_eq!(st.ui_target, UiTarget::Tool(TOOL.into()), "{label}: Properties keeps its subject");
        assert!(st.tool_library.as_ref().and_then(|v| v.editor.as_ref()).is_some_and(|e| e.focus.is_none()), "{label}: the ask is used up");
    }
}

/// A ball nose's corner radius is half its diameter (#263): its Edit
/// focuses the Diameter field, and its hover says so.
#[test]
fn a_ball_nose_corner_radius_edit_focuses_the_diameter() {
    let mut h = shell_harness();
    h.run_steps(2);
    let ball = {
        let st = &h.state().state;
        camcraft_app::tools::catalog()
            .into_iter()
            .find(|(n, t)| t.kind == camcraft_app::tools::ToolKind::BallNose && model::find_by_name(&st.world, n).is_none())
            .expect("the catalog has a ball nose")
    };
    let name = ball.0.to_owned();
    h.state_mut().state.pending.push_back(crate::state::CommandKind::AddTool { name: name.clone(), tool: ball.1 });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Tool(name.clone()));
    h.run_steps(3);
    h.get_by_label(&format!("{EDIT} Corner radius")).click();
    h.run_steps(4);
    assert_eq!(open_on(&h), Some((name, ToolEditorTab::Tool)), "the ball's Tool tab");
    assert_eq!(focused(&h), Some((Role::SpinButton, "Diameter".to_owned())), "the diameter edits a ball's corner");
}

/// The holder pick is a combo: the request scrolls the Tool tab to the row,
/// the combo takes the focus, and the request ends there (#7202), so no
/// other row takes it later.
#[test]
fn the_holder_row_edit_opens_the_tool_tab_and_uses_its_request() {
    let mut h = selected();
    h.get_by_label(&format!("{EDIT} Holder")).click();
    h.run_steps(3);
    assert_eq!(open_on(&h), Some((TOOL.to_owned(), ToolEditorTab::Tool)));
    assert!(library_window(&h).query_all_by_label(crate::egui_app::tool_holder_picker::HOLDER).next().is_some(), "the Tool tab shows the holder row");
    assert_eq!(focused(&h), Some((Role::ComboBox, crate::egui_app::tool_holder_picker::HOLDER.to_owned())), "the holder pick has the focus");
    assert_eq!(crate::egui_app::layout::field_find::open_requests(&h.ctx), 0, "the Tool tab's Holder row used the request");
}

/// A draft that is not saved is not in the library: no line, no button.
#[test]
fn an_unsaved_draft_in_the_shape_window_shows_no_note() {
    // No tool in Properties, which would sync its own tool into the draft.
    let mut h = shell_harness();
    h.run_steps(2);
    // The window keeps no subject that is not a saved tool (its ghost law),
    // so an unsaved draft is the empty subject: the seeded end mill's
    // numbers, not in the document.
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, "");
    h.state_mut().state.tool_ui.exists = false;
    h.run_steps(2);
    assert!(!h.state().state.tool_ui.exists, "the draft is not a saved tool");
    h.get_by_label("Profile").click();
    h.run_steps(3);
    for cutter in [false, true] {
        if cutter {
            h.get_by_label("Draw cutter").click();
            h.run_steps(3);
        }
        assert!(h.query_by_label(NUMBERS_NOTE).is_none(), "cutter {cutter}: no line for an unsaved draft");
        assert!(h.query_by_label(OPEN_TOOL_TAB).is_none(), "cutter {cutter}: no button");
    }
}

#[test]
fn the_shape_windows_profile_tab_names_the_tool_tab_and_opens_it() {
    let mut h = selected();
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    h.run_steps(2);
    assert!(h.query_by_label(NUMBERS_NOTE).is_none(), "the Body tab does not show the line");
    h.get_by_label("Profile").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label(NUMBERS_NOTE).count(), 1, "Draw holder names where the numbers are edited, once");
    h.get_by_label("Draw cutter").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label(NUMBERS_NOTE).count(), 1, "Draw cutter names it too, once");
    assert!(h.state().state.tool_library.is_none(), "the library window is closed");
    h.get_by_role_and_label(Role::Button, OPEN_TOOL_TAB).click();
    h.run_steps(3);
    assert_eq!(open_on(&h), Some((TOOL.to_owned(), ToolEditorTab::Tool)), "the button opens the tool on its Tool tab");
    assert!(h.state().state.tool_shape_editor.is_some(), "the shape window stays open");
}
