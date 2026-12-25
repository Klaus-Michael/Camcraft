//! #3893 (U2 of #3663): the rail - the tools list folded to one narrow
//! column while a tool is open in the window's editor. A row opens that
//! tool in the editor; "All tools" unfolds the full list again. A pick
//! here changes neither the document selection nor Properties.
//! Provenance: our own list-detail layout over egui selectable labels; no
//! HSMWorks material involved.

use crate::egui_app::layout::button;
use egui::Ui;

use crate::state::{ComponentGroup, ErrorScope, State, ToolSource, group_of};
use camcraft_app::tool_numbers;

/// What the user picked in the rail this frame.
pub(super) enum Pick {
    /// Back to the full list.
    List,
    /// Open this tool in the editor.
    Tool(String),
    /// Show this "My library" tool (a library component id) in the My
    /// library list, where Add to document is.
    Library(String),
}

/// #4457: the two group headings of the rail.
pub(crate) const DOCUMENT: &str = "Document";
pub(crate) const LIBRARY: &str = "My library";

/// The "All tools" button, then one row for each document tool, by tool
/// number and name. The open tool is the selected row.
pub(super) fn draw(ui: &mut Ui, state: &mut State) -> Option<Pick> {
    let open = state.tool_library.as_ref().and_then(|v| v.open_tool()).unwrap_or_default().to_owned();
    let mut pick = None;
    if button(ui, "All tools").on_hover_text("close the editor and show the full list").clicked() {
        pick = Some(Pick::List);
    }
    ui.separator();
    let numbers = tool_numbers::numbers(&state.world).unwrap_or_default();
    let lib = state.component_library();
    let solid: Vec<_> = lib
        .all
        .iter()
        .filter(|c| !c.is_builtin() && group_of(&c.component) == ComponentGroup::SolidTools)
        .map(|c| (c.component.id().to_owned(), c.component.name().to_owned()))
        .collect();
    egui::ScrollArea::vertical()
        .id_salt("tool_library_rail")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.strong(DOCUMENT);
            for (name, tool) in super::list::document_tools(state) {
                let number = numbers.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
                ui.horizontal(|ui| {
                    super::super::tool_icons::glyph(ui, super::super::tool_icons::catalog_row_icon(&tool));
                    ui.label(number.map_or_else(|| "T?".to_owned(), |t| format!("T{t}")));
                    if ui.selectable_label(name == open, name.as_str()).clicked() && name != open {
                        pick = Some(Pick::Tool(name.clone()));
                    }
                });
            }
            ui.add_space(6.0);
            ui.strong(LIBRARY);
            if solid.is_empty() {
                ui.weak("no tools in the library");
            }
            for (id, name) in &solid {
                if ui
                    .selectable_label(false, name.as_str())
                    .on_hover_text("show this library tool in My library, where Add to document is")
                    .clicked()
                {
                    pick = Some(Pick::Library(id.clone()));
                }
            }
        });
    pick
}

/// Do what the rail was asked (#4457). A draft with unapplied edits stays
/// until Apply or Cancel; a library tool shows in the My library list.
/// #8275: each draft counts (the holder, body and stack too), the refusal
/// names them, and the list row asks first (`leave_prompt`).
pub(super) fn apply(state: &mut State, pick: Option<Pick>) {
    let drafts = if pick.is_some() { state.unapplied_drafts() } else { Vec::new() };
    match pick {
        Some(Pick::List) => super::leave_prompt::leave(state, crate::state::LeaveEditor::List),
        Some(Pick::Tool(_) | Pick::Library(_)) if !drafts.is_empty() => {
            let why = format!("this tool has unapplied changes in {}: Apply or Cancel before you open another tool", drafts.join(", "));
            state.refuse(ErrorScope::Tool, why);
        }
        Some(Pick::Tool(name)) => state.open_tool_in_library(&name),
        Some(Pick::Library(id)) => {
            state.close_tool_in_library();
            if let Some(v) = state.tool_library.as_mut() {
                v.source = ToolSource::Library;
                v.components.group = None;
                v.components.selected = Some(id);
            }
        }
        None => {}
    }
}
