//! #6570: the detail card of the machine library: the selected machine's
//! name, what its file states, its validation, and its property sheet on
//! the kit's sections and value rows. It reads the catalogue entry and
//! queues nothing. The card says a state word; the reason of a refused
//! machine in use is a row of the Issues card (#6300).
//! Provenance: our own layout over the app's `PropGroup`s and the
//! SolidCraft kit; no HSMWorks material involved.

use egui::Ui;
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, StatusTone, Text, check_status_line, section, status_line, text, value_row};

use camcraft_app::machine::library::MachineEntry;

use super::rows::Row;
use crate::egui_app::machines_pane::VIEWED_HINT;

/// What the card says with no machine picked.
pub(crate) const NOTHING: &str = "Select a machine to see its properties.";

/// Draw the card's content for `e` (its list row is `row`). `why`: why it
/// cannot be assigned, if it cannot.
pub(super) fn draw(ui: &mut Ui, e: &MachineEntry, row: &Row, why: Option<&str>) {
    let t = Tokens::get();
    text(ui, &e.name, Text::Heading("machine-name"));
    text(ui, &row.about, Text::Note("machine-about"));
    text(ui, &row.from, Text::Note("machine-file"));
    let status = if row.refused { CheckStatus::Error } else { CheckStatus::Ok };
    check_status_line(ui, "machine-verdict", &row.verdict, status);
    if row.refused {
        status_line(ui, if row.in_use { "See Issues" } else { VIEWED_HINT }, StatusTone::Dim);
    }
    if let Some(why) = why {
        status_line(ui, why, StatusTone::Dim);
    }
    ui.add_space(t.space_4);
    for g in &e.groups {
        section(ui, ("machine-sheet", &g.title), &g.title, true, |ui| {
            for (label, value) in &g.rows {
                let value = if label == "Kind" { row.kind_label.as_deref().unwrap_or(value) } else { value };
                value_row(ui, label, value);
            }
        });
    }
}
