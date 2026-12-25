//! The raised-rotary rows of a setup's Machine page (#821): how the
//! rotary's centerline is raised by the stack it stands on (rotary
//! subplates and the plates under them), the `nose_to_axis` the
//! index-swing check judges with, and the setup's own measured figure -
//! stated or cleared through `SetupNoseToAxis` (one undoable command per
//! committed edit) - and, under them, the setup's WCS origin from the
//! rotary pivot (`setup_rotary_pivot.rs`, #5465). Drawn only when the
//! machine turns the work on a rotary.
//! Provenance: our own page law over `camcraft_app::rotary_stack`; no
//! vendor material consulted.

use egui::{Id, Ui};
use solidcraft_ui_kit::{StatusTone, Text, row, section as kit_section, status_line, text, value_row};

use camcraft_app::rotary_stack::{self, Rise};
use camcraft_app::units::{self, Unit};

use crate::state::{CommandKind, State};

/// The heading the section draws (the structural twin reads it).
pub(crate) const HEADING: &str = "Rotary centerline";
/// The checkbox that states the setup's own measured figure.
pub(crate) const STATE_OWN: &str = "This setup states its own spindle nose to rotary centerline (measured on its stack)";
/// What the machine file's `nose_to_axis` is called on the page.
const NOSE: &str = "spindle nose to rotary centerline";

/// The section, for setup `ctx` (`None` - the implicit context): the
/// nose rows, then the WCS origin from the rotary pivot (#5465).
pub(super) fn section(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let Some(m) = camcraft_app::machine::of_setup(&state.world, ctx).1 else { return };
    if nose_rows(ui, state, ctx, &m) {
        ui.add_space(4.0);
        super::setup_rotary_pivot::rows(ui, state, ctx, &m);
    }
}

/// The nose rows; `false` when the machine turns no work on a rotary
/// (nothing drawn).
fn nose_rows(ui: &mut Ui, state: &mut State, ctx: Option<&str>, m: &camcraft_app::machine::Machine) -> bool {
    let noses: Vec<(String, Option<f64>)> =
        m.axes.iter().filter(|a| a.rotary && a.turns_part == Some(true)).map(|a| (a.name.clone(), a.nose_to_axis)).collect();
    if noses.is_empty() {
        return false;
    }
    kit_section(ui, ("rotary-section", ctx), HEADING, true, |ui| {
        let u = state.units();
        let shown = |v: f64| format!("{:.4} {}", units::to_display(v, u), u.suffix());
        for (r, n) in &noses {
            value_row(ui, "Machine file", &match n {
                Some(n) => format!("{r} {NOSE} {}", shown(*n)),
                None => format!("{r} states no {NOSE}"),
            });
        }
        let base = noses.iter().filter_map(|(_, n)| *n).fold(f64::INFINITY, f64::min);
        let rise = rotary_stack::rise(&state.world, ctx);
        let mut fresh = base.is_finite().then_some(base);
        match &rise {
            Rise::Table => {
                text(ui, "No rotary subplate in this setup: judged on the machine's figure.", Text::Note("rotary-table"));
            }
            Rise::Stated(_) => {}
            Rise::Stack(s) => {
                value_row(ui, "Raised by", &format!("{}: {}", shown(s.thickness), s.describe()));
                fresh = fresh.map(|b| b - s.thickness).filter(|v| *v > 0.0);
            }
            Rise::Refused(_) => {
                status_line(ui, "Index swing refused", StatusTone::Error);
            }
        }
        let Some(name) = ctx else {
            text(ui, &format!("Add a setup to state its measured {NOSE}."), Text::Note("rotary-add"));
            return;
        };
        let stated = rotary_stack::stated(&state.world, ctx);
        let mut on = stated.is_some();
        if super::layout::checkbox(ui, &mut on, STATE_OWN).changed() {
            let value = if on { Some(fresh.unwrap_or(254.0)) } else { None };
            state.pending.push_back(CommandKind::SetupNoseToAxis { setup: name.to_owned(), value });
        }
        if let Some(v) = stated
            && base.is_finite()
            && rotary_stack::check_stated(&state.world, ctx, v, base).is_err()
        {
            status_line(ui, "Index swing refused", StatusTone::Error);
        }
        if let Some(v) = stated {
            let id = Id::unique(("setup_nose_to_axis", name));
            let mut d = ui.data(|m| m.get_temp::<f64>(id)).unwrap_or_else(|| units::to_display(v, u));
            let speed = if u == Unit::Millimeters { 0.1 } else { 0.1 / 25.4 };
            let suffix = format!(" {}", u.suffix());
            // #5038: the seam's commit policy - typed text waits for Enter, Tab
            // or focus loss, and focus without typing writes nothing.
            let field = super::fields::numeric::Field { suffix: &suffix, ..super::fields::numeric::Field::new(speed) };
            let resp = row(ui, "Measured on this stack", |ui| super::fields::numeric::add(ui, &mut d, super::fields::numeric::UNBOUNDED, field));
            // #1119: the field stands under its check box; it takes the quantity's name.
            let resp = super::fields::named(resp, NOSE);
            if resp.dragged() || resp.has_focus() {
                ui.data_mut(|m| m.insert_temp(id, d));
            }
            if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                ui.data_mut(|m| m.remove::<f64>(id));
                let mm = units::from_display(d, u);
                if (mm - v).abs() > 1e-9 {
                    state.pending.push_back(CommandKind::SetupNoseToAxis { setup: name.to_owned(), value: Some(mm) });
                }
            }
            // #5268: a field that is neither focused nor dragged holds no draft.
            if !resp.has_focus() && !resp.dragged() {
                ui.data_mut(|m| m.remove::<f64>(id));
            }
        } else if let Some(f) = fresh {
            text(ui, &format!("The index swing is judged with {NOSE} {}.", shown(f)), Text::Note("rotary-judged"));
        }
    });
    true
}
