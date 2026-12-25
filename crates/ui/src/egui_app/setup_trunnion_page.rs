//! The trunnion-mount rows of a setup's Machine page (#3592): where the
//! AC trunnion's A pivot stands on the table for this setup (it wins
//! over the machine file's), and the point the work offset is set on.
//! Each committed edit is one undoable `SetupTrunnion` command (one drag
//! is one edit: `xyz_rows.rs`, #5465). Drawn
//! only when the machine is an AC trunnion (an A rotary that carries a C
//! rotary), or when the setup states a mount that must stay clearable.
//! Provenance: our own page law over `camcraft_app::setup_trunnion`; no
//! vendor material consulted.

use egui::Ui;
use solidcraft_ui_kit::{StatusTone, Text, row, section as kit_section, status_line, text, value_row};

use camcraft_app::setup_trunnion::{self, WorkDatum};
use camcraft_app::units;

use crate::state::{CommandKind, State};

use super::xyz_rows::xyz_rows;

/// The heading the section draws (the structural twin reads it).
pub(crate) const HEADING: &str = "Trunnion mount";
/// The checkbox that states the setup's own pivot.
pub(crate) const STATE_OWN: &str = "This setup states where the trunnion A pivot stands (machine coordinates)";
/// The label of the work-datum choice.
pub(crate) const DATUM: &str = "Work offset is set on";
/// The choices of the work datum, in combo order.
pub(crate) const DATUM_CHOICES: [&str; 4] =
    ["C platter centre (A0 C0)", "A pivot", "Part WCS origin (A0 C0)", "A point in machine coordinates"];

fn choice_of(d: Option<WorkDatum>) -> usize {
    match d {
        None | Some(WorkDatum::CPlatter) => 0,
        Some(WorkDatum::APivot) => 1,
        Some(WorkDatum::PartWcs) => 2,
        Some(WorkDatum::Machine(_)) => 3,
    }
}

/// The section, for setup `ctx` (`None` - the implicit context).
pub(super) fn section(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let (pivot, datum) = setup_trunnion::stated(&state.world, ctx);
    let machine = camcraft_app::machine::of_setup(&state.world, ctx).1;
    let rotary = |letter: &str| machine.as_ref().and_then(|m| m.axes.iter().find(|a| a.rotary && a.name == letter));
    let trunnion = rotary("A").is_some() && rotary("C").is_some_and(|c| c.parent.as_deref() == Some("A"));
    if !trunnion && pivot.is_none() && datum.is_none() {
        return;
    }
    let file_pivot = rotary("A").and_then(|a| a.pivot);
    let u = state.units();
    let shown = |v: [f64; 3]| {
        let d = |x: f64| format!("{:.4}", units::to_display(x, u));
        format!("X {} Y {} Z {} {}", d(v[0]), d(v[1]), d(v[2]), u.suffix())
    };
    kit_section(ui, ("trunnion-section", ctx), HEADING, true, |ui| {
        value_row(ui, "Machine file", &match file_pivot {
            Some(p) => format!("A pivot {}", shown(p)),
            None => "states no A pivot".to_owned(),
        });
        let Some(name) = ctx else {
            text(ui, "Add a setup to state its trunnion mount.", Text::Note("trunnion-add"));
            return;
        };
        let send = |state: &mut State, pivot, datum| {
            state.pending.push_back(CommandKind::SetupTrunnion { setup: name.to_owned(), pivot, datum });
        };
        let mut on = pivot.is_some();
        if super::layout::checkbox(ui, &mut on, STATE_OWN).changed() {
            send(state, on.then(|| file_pivot.unwrap_or([0.0; 3])), datum);
        }
        if let Some(p) = pivot
            && let Some(next) = xyz_rows(ui, u, "Trunnion pivot", name, p, None)
        {
            send(state, Some(next), datum);
        }
        let was = choice_of(datum);
        let mut pick = was;
        let rows: Vec<(usize, String, Option<&str>)> = DATUM_CHOICES.iter().enumerate().map(|(i, w)| (i, (*w).to_owned(), None)).collect();
        row(ui, DATUM, |ui| super::layout::kit_choice(ui, ("setup_trunnion_datum", name), &mut pick, &rows, 0.0));
        if pick != was {
            let next = match pick {
                1 => Some(WorkDatum::APivot),
                2 => Some(WorkDatum::PartWcs),
                // The stated point starts where the work offset is now.
                3 => Some(WorkDatum::Machine(
                    setup_trunnion::effective(&state.world, ctx).ok().flatten().map_or([0.0; 3], |m| m.work_datum),
                )),
                _ => None,
            };
            send(state, pivot, next);
        }
        if let Some(WorkDatum::Machine(v)) = datum
            && let Some(next) = xyz_rows(ui, u, "Work datum", name, v, None)
        {
            send(state, pivot, Some(WorkDatum::Machine(next)));
        }
        match setup_trunnion::effective(&state.world, ctx) {
            Ok(Some(m)) => {
                text(ui, &format!("The program is written from the work offset at {}.", shown(m.work_datum)), Text::Note("trunnion-written"));
            }
            Ok(None) => {
                text(ui, "This setup states no mount: the machine file's pivot, the work offset on the C platter centre.", Text::Note("trunnion-none"));
            }
            Err(_) => {
                status_line(ui, "Post refused", StatusTone::Error);
            }
        }
    });
}
