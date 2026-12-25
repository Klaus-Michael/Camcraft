//! #7697: the tester's complaint - a "Project tools" section with a row per
//! tool ate the Browser's height with 15 or more tools - settled by taking
//! the rows out and leaving the tool library window as the tools' one door.
//! A tool now has no row of its own at any tool count; each setup keeps its
//! one-line "Tools in this setup" row; the Browser's View door still opens
//! the window, and the window still opens, edits and deletes the same tool.
//! Gate map: covers ui::egui_app::browser_tree, ui::egui_app::browser_kit,
//! ui::egui_app::browser_pane, ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! browser row data; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::tool_library_editor::{H, library_window};
use super::*;
use crate::egui_app::browser_kit;
use crate::egui_app::tool_library_dialog::frame::{APPLY, DELETE};

const TOOL: &str = "EM-0600-4FL";
const FIFTEEN: usize = 15;

/// The document with fifteen tools: the seed's and fourteen from the
/// catalog, added one undoable `AddTool` each.
fn fifteen_tools(h: &mut H) -> Vec<String> {
    for (name, tool) in camcraft_app::tools::catalog() {
        if h.state().state.tool_names().len() >= FIFTEEN {
            break;
        }
        let state = &h.state().state;
        if model::find_by_name(&state.world, name).is_some() || !crate::machine_modes::tool_kind_offered(&state.world, tool.kind) {
            continue;
        }
        h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.to_owned(), tool });
        h.run_steps(2);
    }
    let names = h.state().state.tool_names();
    assert_eq!(names.len(), FIFTEEN, "the document holds fifteen tools: {names:?}");
    names
}

/// A fifteen-tool project builds no Browser row per tool: not one leaf, not
/// one kit key, and the setup's one-line row still counts what it uses.
#[test]
fn fifteen_tools_build_no_browser_row_per_tool() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (rows, leaves) = {
        let names = fifteen_tools(&mut h);
        let state = &h.state().state;
        let (rows, leaves) = panes::browser_rows(state);
        for name in &names {
            assert!(!rows.iter().any(|row| row.label == *name), "the Browser builds no row for the tool {name}");
        }
        (rows, leaves)
    };
    let keys = browser_kit::keys(&rows, &leaves);
    assert!(
        !keys.iter().any(|k| k == "tool:" || k == "/tool:" || k.contains("/tool:")),
        "no kit row stands for a tool: {:?}",
        keys.iter().filter(|k| k.contains("tool")).collect::<Vec<_>>()
    );
    let line = rows
        .iter()
        .find(|row| row.label == "Tools in this setup")
        .expect("the setup's one-line tools row stands");
    assert_eq!(line.depth, 1, "one line under its setup, not one row per tool");
    assert_eq!(line.suffix, "1 tool", "it counts the tools the setup's operations use");
    assert!(!rows.iter().any(|row| row.label == "Project tools"), "no project tools section");
}

/// The tools' one door: the View menu's "Tool library…" opens the window,
/// the window opens the tool, edits it (Apply) and deletes it after a named
/// confirm - every access the Browser's row gave before #7697.
#[test]
fn the_window_is_the_one_door_to_open_edit_and_delete() {
    let mut h = shell_harness();
    h.run_steps(2);
    let _ = fifteen_tools(&mut h);

    // The door from the Browser stays.
    open_view_menu(&mut h);
    h.get_by_label("Tool library…").click();
    h.run_steps(3);
    assert!(h.state().state.tool_library.is_some(), "the View menu opens the tool library window");

    // Open: the row's click's access.
    h.state_mut().state.open_tool_in_library(TOOL);
    h.run_steps(3);
    let opened = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    assert_eq!(opened.as_deref(), Some(TOOL), "the window opens the tool in its editor");
    let editable = {
        let window = library_window(&h);
        window.query_by_role_and_label(Role::Button, APPLY).is_some()
    };
    assert!(editable, "the editor's Apply is the edit door");
    assert!(
        h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).map(|e| e.draft.name.as_str()) == Some(TOOL),
        "the editor's draft is the tool's, ready to edit"
    );

    // Delete: the door Properties' page had, now in the window.
    {
        let window = library_window(&h);
        window.get_by_role_and_label(Role::Button, DELETE).scroll_to_me();
    }
    h.run_steps(3);
    library_window(&h).get_by_role_and_label(Role::Button, DELETE).click();
    h.run_steps(3);
    let confirm = format!("Delete {TOOL}");
    assert!(h.query_by_label(&confirm).is_some(), "the delete asks first, naming the tool");
    assert!(model::find_by_name(&h.state().state.world, TOOL).is_some(), "one click deletes nothing");
    h.get_by_label(&confirm).click();
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, TOOL).is_none(), "the confirm deletes the tool");
}
