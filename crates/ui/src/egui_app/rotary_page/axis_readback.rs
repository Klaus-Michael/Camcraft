//! The resolved rotation axis, as read-only rows: its source, a point and
//! its direction in the setup frame (moved out of `rotary_page.rs` by the
//! 400-line law; a pure move).
//!
//! Provenance: our own UI over our own axis law; no vendor material.

use super::*;

pub(in crate::egui_app) fn axis_readback(ui: &mut Ui, unit: Unit, axis: Option<camcraft_app::rotary_stated::ResolvedAxis>) {
    use super::super::layout::readout;
    use camcraft_app::rotary_stated::AxisSource;

    let source = match axis.map(|axis| axis.source) {
        Some(AxisSource::Stated) => "Stated by operation",
        Some(AxisSource::Machine) => "Stated by machine",
        Some(AxisSource::Fitted) => "Fitted from model",
        None => "Unavailable",
    };
    prop_row(ui, "Resolved rotation axis", |ui| readout(ui, source));
    if let Some(axis) = axis {
        let p = axis.line.origin;
        let d = axis.line.dir;
        let [x, y, z] = [p.x, p.y, p.z].map(|v| units::len(v, unit, 3));
        prop_row(ui, "Axis point (setup frame)", |ui| {
            readout(ui, format!("({x}, {y}, {z}) {}", unit.suffix()))
        });
        prop_row(ui, "Axis direction", |ui| {
            readout(ui, format!("({:.4}, {:.4}, {:.4})", d.x, d.y, d.z))
        });
    }
}
