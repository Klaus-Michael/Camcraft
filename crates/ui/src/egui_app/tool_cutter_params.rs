//! The drawn cutter's parameters (#93 slice 3): inside the Draw cutter
//! view, the numbers each milling kind's outline is drawn from - the
//! cutter's diameter, the kind's tip (a ball's radius, a bull's corner,
//! a drill's point or a chamfer mill's cone), the flute length, the
//! shank - plus a neck, which a tool states no number for and so lives
//! in the outline alone. They edit the editor's draft: a Parametric
//! outline is redrawn from them, a Custom one carried onto them, and the
//! side view beside follows every keystroke. Nothing here is a command;
//! Apply cutter lands numbers and outline together.
//! Provenance: our own pane over `app::cutter_fit`; the tip parameters
//! are the handbook's tool drawing. No vendor material consulted.

use egui::Ui;

use camcraft_app::cutter_fit::Neck;
use camcraft_app::tools::ToolKind;
use camcraft_app::units::{self, Unit};

use super::tool_profile_page::{bad_ink, len_cell};
use crate::state::State;

/// The parameters grid and the neck row, above the points table.
pub(super) fn params_block(ui: &mut Ui, state: &mut State, u: Unit) {
    // #7413: the short labels stay on one line; the shape window wraps its
    // notes, and a label wrapped word by word ("shank / length") reads worse.
    ui.scope(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        egui::Grid::new("tool_cutter_params").num_columns(4).spacing([6.0, 2.0]).show(ui, |ui| {
            let t = &mut state.tool_ui;
            // #3369: a form mill's outline sets its diameter and flute length
            // (`ToolUi::to_tool` writes them over the draft), so they are
            // shown here, never typed - as on the Tool tab.
            let form = t.tool_kind() == ToolKind::FormMill;
            let diameter = ui.label("cutter Ø");
            size_cell(ui, u, &mut t.diameter, form, diameter.id);
            match t.tool_kind() {
                // #263: a ball's corner IS its ball - shown, never edited.
                ToolKind::BallNose | ToolKind::Probe => {
                    ui.label("ball R");
                    ui.label(units::len(t.diameter * 0.5, u, 3));
                }
                ToolKind::BullNose => {
                    let radius = ui.label("corner R");
                    len_cell(ui, u, &mut t.corner_r).labelled_by(radius.id);
                }
                ToolKind::Drill | ToolKind::SpotDrill => angle(ui, "point angle °", &mut t.tip_angle),
                ToolKind::CenterDrill => angle(ui, "cone angle °", &mut t.tip_angle),
                ToolKind::Taper => angle(ui, "cone angle °", &mut t.tip_angle),
                ToolKind::Dovetail => angle(ui, "flank angle °", &mut t.tip_angle),
                // #3369: a form mill's tip is its form, edited on the Tool tab.
                ToolKind::FormMill => {
                    ui.label("form");
                    ui.label(t.form.as_ref().and_then(|f| f.preset).map_or("drawn outline", |p| p.name()));
                }
                _ => {
                    ui.label("");
                    ui.label("");
                }
            }
            ui.end_row();
            let flutes = ui.label("flutes");
            size_cell(ui, u, &mut t.flute_len, form, flutes.id);
            if t.tool_kind() == ToolKind::Dovetail {
                let corner = ui.label("corner R");
                len_cell(ui, u, &mut t.corner_r).labelled_by(corner.id);
            } else {
                ui.label("");
                ui.label("");
            }
            ui.end_row();
            let diameter = ui.label("shank Ø");
            len_cell(ui, u, &mut t.shank_d).labelled_by(diameter.id);
            let length = ui.label("shank length");
            len_cell(ui, u, &mut t.shank_len).labelled_by(length.id);
            ui.end_row();
        });
    });
    neck_row(ui, state, u);
}

/// Neck on/off and its diameter and length: on draws the kind's tip, a
/// straight neck up from the flute top and the stated shank (Custom);
/// off is the numbers' own outline again (Parametric).
fn neck_row(ui: &mut Ui, state: &mut State, u: Unit) {
    let neck = state.cutter_neck();
    ui.horizontal(|ui| {
        let mut on = neck.is_some();
        let toggled = ui
            .checkbox(&mut on, "Neck")
            .on_hover_text("a relieved neck between the flutes and the shank; drawing it replaces a hand-drawn outline")
            .changed();
        if toggled {
            let t = &state.tool_ui;
            let start = Neck { d: 0.9 * t.diameter.min(t.shank_d), len: 0.5 * t.shank_len };
            state.set_cutter_neck(on.then_some(start));
        } else if let Some(mut n) = neck {
            let diameter = ui.label("neck Ø");
            let a = len_changed(ui, u, &mut n.d, diameter.id);
            let length = ui.label("neck length");
            let b = len_changed(ui, u, &mut n.len, length.id);
            if a || b {
                state.set_cutter_neck(Some(n));
            }
        }
    });
    if let Some(why) = &state.tool_cutter_ui.neck_refusal {
        ui.colored_label(bad_ink(), why);
    }
}

/// A length cell, or the length as a label when the form outline sets it.
fn size_cell(ui: &mut Ui, u: Unit, v: &mut f64, shown_only: bool, label: egui::Id) {
    if shown_only {
        ui.label(units::len(*v, u, 3)).on_hover_text("set by the form outline; edit the form on the Tool tab");
    } else {
        len_cell(ui, u, v).labelled_by(label);
    }
}

/// A length cell that says whether it changed.
fn len_changed(ui: &mut Ui, u: Unit, v: &mut f64, label: egui::Id) -> bool {
    let before = *v;
    len_cell(ui, u, v).labelled_by(label);
    before.to_bits() != v.to_bits()
}

/// A degrees cell (no unit lens).
fn angle(ui: &mut Ui, label: &str, v: &mut f64) {
    let caption = ui.label(label);
    // #5038: the seam's commit policy - focus without typing writes nothing.
    let size = Some(egui::vec2(54.0, ui.spacing().interact_size.y));
    let field = super::fields::numeric::Field { size, ..super::fields::numeric::Field::new(0.5) };
    super::fields::numeric::add(ui, v, super::fields::numeric::UNBOUNDED, field).labelled_by(caption.id);
}
