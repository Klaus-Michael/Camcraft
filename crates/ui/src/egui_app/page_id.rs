//! The id of the page in the Properties pane. The fields of a page keep their
//! state (typed text, a pending number, the first number shown, a refusal) in
//! egui's data under ids that come from where the field is drawn; two
//! operations of one kind draw the same fields in the same place. The fields
//! of the page belong to the thing it edits (`fields::owner`), by its entity
//! (a rename keeps the typed text; a new operation under an old name does not
//! inherit it).
//! Provenance: our own page law over egui's documented ids; no vendor material.

use crate::state::{State, UiTarget};
use camcraft_app::model;

/// What the page edits, as an id: the entity of an operation, a tool or a
/// model, else the target itself, and always the document and the active
/// setup (two documents can have the same page open).
pub(in crate::egui_app) fn of(state: &State) -> String {
    let target = state.pane_target();
    let thing = match &target {
        UiTarget::Operation(n) | UiTarget::Tool(n) | UiTarget::Model(n) => entity(state, n),
        other => format!("{other:?}"),
    };
    let kind = std::mem::discriminant(&target);
    format!("{kind:?}|{thing}|{}|{:?}", state.document_key(), camcraft_app::setup::active(&state.world))
}

/// The thing `name` in a window or a row of its own, as an id: its entity
/// and its document.
pub(in crate::egui_app) fn named(state: &State, name: &str) -> String {
    format!("{}|{}", entity(state, name), state.document_key())
}

/// What the tool library window edits, as an id and a name: the open
/// component (a holder is one) or the open tool, else the window itself.
pub(in crate::egui_app) fn in_library(state: &State) -> (String, String) {
    let view = state.tool_library.as_ref();
    if let Some(d) = view.and_then(|v| v.component_edit.as_ref()) {
        return (format!("component {}|{}", d.id, state.document_key()), d.name.clone());
    }
    match view.and_then(|v| v.open_tool()) {
        Some(tool) => (named(state, tool), tool.to_owned()),
        None => ("tool library".to_owned(), "The tool library".to_owned()),
    }
}

fn entity(state: &State, name: &str) -> String {
    model::find_by_name(&state.world, name).map_or_else(|| format!("new {name}"), |e| format!("{e:?}"))
}

/// A word for the page that a typed number was left on.
pub(in crate::egui_app) fn label(state: &State) -> String {
    match state.pane_target() {
        UiTarget::Operation(n) | UiTarget::Tool(n) | UiTarget::Model(n) | UiTarget::SetupNode(n, _) if !n.is_empty() => n,
        UiTarget::Stock => "Stock".to_owned(),
        UiTarget::Wcs => "Work zero".to_owned(),
        _ => "The page".to_owned(),
    }
}
