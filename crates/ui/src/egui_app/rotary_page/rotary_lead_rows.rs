//! The rotary twins' Lead in / Lead out tab (#7479 slice A): Rotary
//! Parallel's and Rotary Contour's pass lead, named like the 2D Contour's
//! lead - the "Lead in/out" kind, then the "Lead arc radius" row. Only
//! the tangential kind is offered: the rotary lead law plans a half
//! circle in the plane of the pass and the station radial, nothing else.
//! Draws into the draft params; the page's Apply rides the command
//! history.
//!
//! Provenance: our own UI over the 2D Contour's lead rows; no vendor
//! material or text.

use egui::Ui;

use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;
use camcraft_app::units::Unit;

use super::super::fields::{combo, num};
use super::super::layout::{hint, prop_row};

/// The kinds the combo offers, the 2D Contour's names.
const KINDS: [&str; 2] = ["None", "Tangential"];
/// The radius a fresh Tangential pick seeds, mm.
const SEED_RADIUS: f64 = 2.0;

/// The tab's rows when `params` is a rotary twin; `false` for any other
/// kind (nothing drawn).
pub(super) fn rows(ui: &mut Ui, u: Unit, params: &mut OpParams) -> bool {
    let (OpParams::RotaryContour { pass_lead, .. } | OpParams::RotaryParallel { pass_lead, .. }) = params else {
        return false;
    };
    let mut idx = usize::from(pass_lead.radius().is_some());
    let before = idx;
    prop_row(ui, "Lead in/out", |ui| combo(ui, "rotary_pass_lead", &mut idx, &KINDS));
    if idx != before {
        *pass_lead = if idx == 1 { RotaryLead::Tangential { radius: SEED_RADIUS } } else { RotaryLead::None };
    }
    if let RotaryLead::Tangential { radius } = pass_lead {
        prop_row(ui, "Lead arc radius", |ui| num(ui, u, radius));
        hint(
            ui,
            "each pass is entered and left along a half circle tangent to it, in the plane of the pass and the radial; \
             the rotary holds still through it. A lead that is not proven clear of the part, or that does not fit under \
             the retract radius, is left out: that pass keeps its plunge or lift, and the notes name it",
        );
    }
    true
}
