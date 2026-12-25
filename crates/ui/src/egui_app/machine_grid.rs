//! The machine overview as kit value rows (#745, #6570): labels in one
//! aligned column, values wrapping to the page. Rows come from
//! `Machine::rows`, so the page and the editor header cannot drift (the editor
//! header draws the same rows in `machine_table.rs`).
//!
//! Provenance: our own layout over the SolidCraft kit's `value_row`; no HSMWorks material involved.

use camcraft_app::machine::Machine;
use camcraft_app::units::Unit;
use egui::Ui;
use solidcraft_ui_kit::value_row;

/// Draw `m` as label | value rows, plus any `extra` rows (e.g. Source).
pub(super) fn machine_grid(ui: &mut Ui, m: &Machine, unit: Unit, extra: &[(&str, String)]) {
    let rows = m.rows(unit);
    let all = rows.iter().map(|(k, v)| (*k, v.as_str())).chain(extra.iter().map(|(k, v)| (*k, v.as_str())));
    for (label, value) in all {
        value_row(ui, label, value);
    }
}
