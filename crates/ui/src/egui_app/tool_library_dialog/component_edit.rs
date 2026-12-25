//! #3898 (U7 of #3663): the component editor of the tool library window -
//! one document component (a user holder, an insert, a cutter body) with
//! its name, an insert's ISO 1832 code and a holder's gauge length, its
//! library status and the tools built from it. The values are the
//! window's own draft (`ComponentDraft`); only "Apply component" lands
//! them, as one undoable `EditDocumentComponent` that derives each of
//! those tools again in the same undo step. A holder's gauge length is
//! offered when its built-in shape is known (`holder_entry`): the outline
//! is the holder library's at the new length, only when the holder's own
//! outline is that holder's with its body section longer or shorter
//! (`ComponentGeometry::regauged_holder`, #4496); else the edit is refused
//! by name, and the library body is never drawn over other steel.
//! #4390: a holder with a clamp has "Edit outline…" here too, so an
//! outline that is no library outline any more can be edited again.
//! Provenance: our own editor over our own component commands; no
//! HSMWorks material involved.

use crate::egui_app::layout::{button, button_enabled};
use egui::{RichText, Ui};

use camcraft_app::component::{ADAPTIVE_PORT, ComponentKind, CuttingItem, ToolComponent};
use camcraft_app::component_geometry::ComponentGeometry;
use camcraft_app::component_library::SyncStatus;
use camcraft_app::insert_iso1832::InsertSpec;
use camcraft_app::schema::DocumentComponent;
use camcraft_app::tool_assembly as ta;

use crate::egui_app::fields::numeric::{Field, add};
use crate::egui_app::layout::{name_by_row, prop_row, text_row};
use crate::state::{ComponentAction, ComponentDraft, ErrorScope, State, draft_of, gauge_of, holder_entry};

/// #3643: the mesh body group (Body from file…).
pub(crate) mod mesh;

/// The way back to the page the editor was opened from: since #4334 the
/// frame's header button.
#[cfg(test)]
pub(crate) const BACK: &str = super::frame::BACK;
pub(crate) const APPLY: &str = "Apply component";
pub(crate) const NAME: &str = "Component name";
pub(crate) const CODE: &str = "Insert code";
pub(crate) const GAUGE: &str = "Holder gauge length (mm)";

/// The component and geometry the draft describes, or why not.
pub(crate) fn build(d: &ComponentDraft, row: &DocumentComponent) -> Result<(ToolComponent, ComponentGeometry), String> {
    let kind = match row.component.kind() {
        ComponentKind::CuttingItem(CuttingItem::Insert(_)) => {
            let spec = InsertSpec::parse(d.code.trim()).map_err(|e| format!("insert code '{}': {e}", d.code.trim()))?;
            ComponentKind::CuttingItem(CuttingItem::Insert(spec))
        }
        k => k.clone(),
    };
    let component = ToolComponent::new(&d.id, d.name.trim(), kind).map_err(|e| e.to_string())?;
    let geometry = match (d.gauge, holder_entry(row)) {
        (Some(g), Some(entry)) if Some(g) != gauge_of(row) => {
            row.geometry.regauged_holder(&entry, ADAPTIVE_PORT, g).map_err(|e| format!("gauge length {g} mm: {e}"))?
        }
        _ => row.geometry.clone(),
    };
    Ok((component, geometry))
}

/// Open document component `id` in the editor, on the page shown now.
pub(crate) fn open(state: &mut State, id: &str) {
    let Some(row) = ta::component(&state.world, id) else {
        return;
    };
    if let Some(v) = state.tool_library.as_mut() {
        v.component_edit = Some(draft_of(&row));
    }
}

pub(super) fn close(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.component_edit = None;
    }
}

/// The open draft and its document row, from State's cache (a still frame
/// reads no table). `None` when no component is open, or when it left the
/// document.
pub(super) fn current(state: &mut State) -> Option<(ComponentDraft, DocumentComponent, SyncStatus, Vec<String>)> {
    let d = state.tool_library.as_ref().and_then(|v| v.component_edit.clone())?;
    let derived = state.component_derived(None);
    let (row, status, users) = derived.rows.iter().find(|(r, _, _)| r.component.id() == d.id).cloned()?;
    // #4390: a command (an outline edit, a STEP import, an undo) made the
    // holder a form shape or took that away: read the draft again, so the
    // window shows the holder form or this editor as the row now needs.
    if d.shape.is_some() != crate::state::shape_of(&row).is_some() {
        let d = draft_of(&row);
        if let Some(v) = state.tool_library.as_mut() {
            v.component_edit = Some(d.clone());
        }
        return Some((d, row, status, users));
    }
    Some((d, row, status, users))
}

/// #4334: the draft differs from the component (the footer's Apply).
pub(super) fn changed(state: &mut State) -> bool {
    current(state).is_some_and(|(d, row, _, _)| d != draft_of(&row))
}

/// #4334: the footer's "Apply component" - one undoable
/// `EditDocumentComponent`, or the refusal by name.
pub(super) fn apply(state: &mut State) {
    let Some((d, row, _, _)) = current(state) else {
        return;
    };
    if d == draft_of(&row) {
        return;
    }
    match build(&d, &row) {
        Ok(edit) => state.queue_component(ComponentAction::Edit(Box::new(edit))),
        Err(e) => state.refuse(ErrorScope::Tool, format!("component not changed: {e}")),
    }
}

pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let Some((mut d, row, status, users)) = current(state) else {
        // Deleted (or undone) under the editor: back to the list.
        close(state);
        return;
    };
    let mut ask = None;
    // #4334: the way back and the name head the window (the frame).
    ui.weak(format!("{} · {}", super::components::kind_text(&row.component), d.id));
    ui.separator();
    super::super::issues_card::tool_library_reasons::refusal_word(ui, state);
    if super::holder_form::outline::draw(ui, state, &row) {
        return;
    }
    // #6302: the rows stand on the kit row; the labels name their controls.
    text_row(ui, NAME, &mut d.name, "tool_library_component_name", 260.0);
    if matches!(row.component.kind(), ComponentKind::CuttingItem(CuttingItem::Insert(_))) {
        text_row(ui, CODE, &mut d.code, "tool_library_component_code", 160.0)
            .on_hover_text("the ISO 1832 designation, for example CCMT09T304");
    }
    if let Some(g) = d.gauge.as_mut() {
        prop_row(ui, GAUGE, |ui| {
            // #5038: the seam's commit policy - focus without typing writes nothing.
            let r = add(ui, g, 1.0..=1000.0, Field::new(0.5));
            name_by_row(ui, r)
                .on_hover_text("from the gauge line to the nose face; the outline is the built-in holder's at this length")
        });
    }
    let (machine, tool) = super::components::sides(&row.component);
    prop_row(ui, "Machine side", |ui| ui.label(machine));
    prop_row(ui, "Tool side", |ui| ui.label(tool));
    prop_row(ui, "Library", |ui| ui.label(super::components::status_text(&status)));
    ui.add_space(4.0);
    ui.label(RichText::new("USED BY").small().weak());
    if users.is_empty() {
        ui.weak("No tool stack uses this component.");
    } else {
        ui.label(format!(
            "Shared by {} tool(s): {}. Apply component changes each of them in the same undo step.",
            users.len(),
            users.join(", ")
        ));
    }
    mesh::draw(ui, state, &row);
    ui.separator();
    // #4334: Apply component stands in the frame's footer.
    ui.horizontal_wrapped(|ui| {
        let differs = matches!(status, SyncStatus::UpdateAvailable { .. });
        if button_enabled(ui, differs, super::components::SYNC)
            .on_hover_text("take the library copy into the document; each tool built from it follows (one undo step)")
            .on_disabled_hover_text("the component does not differ from a library copy")
            .clicked()
        {
            ask = Some(ComponentAction::Sync { id: d.id.clone() });
        }
        if button(ui, super::components::SAVE)
            .on_hover_text("write this component to your library file and link it (the file write has no undo)")
            .clicked()
        {
            ask = Some(ComponentAction::SaveToLibrary { id: d.id.clone() });
        }
        if super::holder_form::outline::editable(&row) {
            let clean = d == draft_of(&row);
            let edit = button_enabled(ui, clean, super::holder_form::EDIT_OUTLINE);
            let edit = edit.on_disabled_hover_text(super::holder_form::OUTLINE_DIRTY);
            if edit.on_hover_text("edit the holder's outline point by point; each tool built from it follows").clicked() {
                super::holder_form::outline::open(ui.ctx(), &row);
            }
        }
    });
    if let Some(v) = state.tool_library.as_mut() {
        v.component_edit = Some(d);
    }
    if let Some(a) = ask {
        state.queue_component(a);
    }
}
