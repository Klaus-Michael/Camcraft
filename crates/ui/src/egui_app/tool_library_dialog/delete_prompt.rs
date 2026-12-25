//! #6294: "Delete from My library" asks first. The button only names the row
//! (`ComponentsView::delete_ask`); this kit decision prompt (`kit_prompt`)
//! has a confirm that names the component, and only that
//! confirm queues the delete. Enter answers nothing; Cancel, Escape and the
//! close button drop only the question and keep the dialog (#6176).
//! #7697: the same shape is the tool editor's Delete - the one door to a
//! document tool's delete now that the Browser lists no tools. Its confirm
//! names the tool, and only that confirm queues `CommandKind::DeleteTool`,
//! the command Properties' page queues; a name that the document no longer
//! owns drops the question without a delete.
//!
//! Provenance: our own glue over the kit prompt of the fixture library; no
//! vendor material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::state::{CommandKind, ComponentAction, State};

/// Draw the prompt while a delete waits. A row that is gone, or that a
/// built-in now stands for, drops the question without a delete.
pub(super) fn show(ctx: &egui::Context, state: &mut State) {
    let Some(id) = state.tool_library.as_ref().and_then(|v| v.components.delete_ask.clone()) else {
        return;
    };
    let lib = state.component_library();
    let Some(name) = lib.all.iter().find(|c| c.component.id() == id && !c.is_builtin()).map(|c| c.component.name().to_owned()) else {
        drop_question(state);
        return;
    };
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryDelete);
    let ok = kit_prompt::named("Delete", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-delete-prompt"), ("delete", "Delete from My library", Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Delete '{name}' from your library file? There is no undo: the file is not the document."));
    });
    match answer {
        Some(Action::Ok) => {
            drop_question(state);
            state.queue_component(ComponentAction::DeleteFromLibrary { id });
        }
        Some(_) => drop_question(state),
        None => {}
    }
}

fn drop_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.components.delete_ask = None;
    }
}

/// #7697: the tool editor's Delete asks first. The question names the tool
/// ("Confirm delete EM-0600-4FL", the words the Browser's old menu used for
/// this command) and its confirm is `named` ("Delete EM-0600-4FL"); Enter
/// answers nothing, Cancel, Escape and the close button keep the tool.
pub(super) fn show_tool(ctx: &egui::Context, state: &mut State) {
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.tool_delete_ask.clone()) else {
        return;
    };
    // The document must still own the tool: a delete at another door, an
    // undo or a rename drops the question without a delete.
    if !super::owns_tool(state, &name) {
        drop_tool_question(state);
        return;
    }
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryToolDelete);
    let ok = kit_prompt::named("Delete", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let title = format!("Confirm delete {name}");
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-tool-delete-prompt"), ("delete", title.as_str(), Tone::Danger), &labels, keys, |ui| {
        kit_prompt::message(ui, format!("Delete the tool '{name}' from this document? Every operation that uses it is blocked by name until you undo or pick another tool."));
    });
    match answer {
        Some(Action::Ok) => {
            drop_tool_question(state);
            state.pending.push_back(CommandKind::DeleteTool(name));
        }
        Some(_) => drop_tool_question(state),
        None => {}
    }
}

fn drop_tool_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.tool_delete_ask = None;
    }
}
