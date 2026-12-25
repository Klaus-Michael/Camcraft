//! The tool editor's drawn cutter (#93 slice 2): the Profile tab's Draw
//! cutter view - a milling tool's own cutter, neck and shank as a spun
//! half-outline, Parametric (drawn from its numbers) or Custom (a table
//! of points with optional arcs that must keep agreeing with them), the
//! live refusal by name, and Apply cutter, which queues the one command.
//! #2007: the tool's one to-scale preview draws the draft. #93
//! slice 3: the kind's parameters sit above the points
//! (`tool_cutter_params`) and drive the outline.
//! Provenance: our own pane over `app::cutter_profile` and
//! `app::tool_cutter`. No vendor material consulted.

use egui::Ui;

use camcraft_app::cutter_profile;
use camcraft_app::units::{self, Unit};

use super::tool_profile_page::{bad_ink, points};
use crate::state::ErrorScope;
use crate::state::State;

pub(super) fn cutter_section(ui: &mut Ui, state: &mut State, exists: bool, u: Unit) {
    if !exists {
        ui.strong("Cutter profile");
        ui.label("Add the tool first, then draw its cutter.");
        return;
    }
    state.sync_tool_cutter_ui();
    // #2397, #7413: the parameters and Apply, then the points and the
    // cutter line - side by side when the window has the room.
    super::tool_profile_page::columns(ui, state, u, cutter_controls, cutter_view);
}

/// The cutter's outline controls: what landed, Parametric / Custom, the
/// kind's parameters, and Apply cutter.
fn cutter_controls(ui: &mut Ui, state: &mut State, u: Unit) {
    ui.strong("Cutter profile");
    let landed = state.editor_tool_cutter();
    ui.label(if landed.is_some() { "In use: a drawn cutter outline" } else { "In use: the cutter from the dimensions" });
    let custom = state.tool_cutter_ui.custom;
    ui.horizontal(|ui| {
        if ui
            .selectable_label(!custom, "Parametric")
            .on_hover_text("the cutter, neck and shank its numbers draw, redrawn as they change")
            .clicked()
        {
            state.set_cutter_custom(false);
        }
        if ui
            .selectable_label(custom, "Custom")
            .on_hover_text("edit the outline point by point; it must keep the stated diameter, flute and shank lengths")
            .clicked()
        {
            state.set_cutter_custom(true);
        }
    });
    // #93 slice 3: the kind's parameters, editing the draft numbers -
    // re-synced at once so outline and numbers agree this very frame.
    super::tool_cutter_params::params_block(ui, state, u);
    state.sync_tool_cutter_ui();
    let custom = state.tool_cutter_ui.custom;
    // #93 slice 3: edited numbers make an Apply worth landing too.
    let moved = state.editor_tool_changed();
    let can = custom || landed.is_some() || moved;
    if ui
        .add_enabled(can, egui::Button::new("Apply cutter"))
        .on_hover_text(if custom {
            "land the drawn cutter, and any edited numbers with it, on the tool (one undo step); toolpaths and checks keep reading the numbers"
        } else {
            "drop the drawn cutter: the outline its numbers draw again (one undo step)"
        })
        .clicked()
    {
        // #5960: a value still being typed lands as Enter would; text
        // that is no length refuses the apply by the cell's name.
        let settled = if custom { points::settle(ui.ctx(), points::CUTTER, &mut state.tool_cutter_ui.points, u) } else { Ok(()) };
        match settled {
            Ok(()) => state.queue_apply_tool_cutter(),
            Err(why) => state.refuse(ErrorScope::Tool, format!("cutter not changed: {why}")),
        }
    }
    // #7414: where the tool's own numbers are edited.
    super::tool_summary::numbers_note_in_column(ui, state);
}

/// The points table and the flat side view, with the live refusal.
fn cutter_view(ui: &mut Ui, state: &mut State, u: Unit) {
    let custom = state.tool_cutter_ui.custom;
    let ink = super::colorvision::text_inks(ui, &state.session_prefs).error;
    let (insert, remove) = points::show(ui, points::CUTTER, &mut state.tool_cutter_ui.points, u, custom, ink);
    if let Some(i) = insert {
        state.insert_cutter_point(i);
    }
    if let Some(i) = remove {
        state.remove_cutter_point(i);
    }
    let tool = state.tool_ui.to_tool();
    let points = state.tool_cutter_ui.points.clone();
    let check = cutter_profile::check(&tool, points);
    // #2007: the one to-scale preview draws this draft
    // (`tool_preview_inputs::preview_inputs`); no second view here.
    match &check {
        Ok(s) => {
            ui.label(format!(
                "cutter Ø {} {}, flutes {} {}, overall {} {}",
                units::len(tool.diameter, u, 2),
                u.suffix(),
                units::len(tool.flute_len, u, 1),
                u.suffix(),
                units::len(s.points().last().map_or(0.0, |p| p.z), u, 1),
                u.suffix()
            ));
        }
        Err(e) => {
            ui.colored_label(bad_ink(), e.to_string());
        }
    }
}
