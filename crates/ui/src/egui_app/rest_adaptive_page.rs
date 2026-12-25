//! The "Rest machining" group on the 2D Adaptive page (`Passes` tab, #2884).
//!
//! The 2D Adaptive reads the previous operations only (#1446): the group
//! carries the on/off switch, the stock-source line and the "Rest
//! allowance" row - no stock-from combo and no previous-tool rows,
//! because there is no other source to choose. The refusals of
//! `operation::rest_op` show in the group before Apply.
//!
//! Provenance: our own UI over the `RestParams` model of
//! `camcraft_app::machining2d`; no vendor material or text consulted.

use egui::Ui;

use camcraft_app::machining2d::{AdaptiveMethod, RestParams, RestSource};
use camcraft_app::operation::rest_op::adaptive_rest_refusal_fields;
use camcraft_app::units::Unit;

use super::fields::num_row;
use super::layout::{consequence, group, prop_row_hint};

/// The params the switch seeds: the previous operations of this setup
/// (the source #1446 fixes), with the zeros the generator's own seed
/// starts from.
fn seed() -> RestParams {
    RestParams {
        source: RestSource::PreviousOperations,
        previous_tool_diameter: 0.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

/// Draws the optional "Rest machining" group inside 2D Adaptive's
/// `Passes` tab, after the shared roughing pane. `method` to `tilted`
/// are the draft values the pane reads: the rest planner's refusals
/// follow them. Edits ride the page draft and commit via
/// `EditOperationParams` on Apply.
pub(super) fn rest_group(
    ui: &mut Ui,
    u: Unit,
    method: AdaptiveMethod,
    blend_turns: bool,
    corner_relief_on: bool,
    tilted: bool,
    rest: &mut Option<RestParams>,
) {
    let mut armed = rest.is_some();
    let g = group(ui, "Rest machining", Some(&mut armed), |ui| {
        if let Some(r) = rest.as_mut() {
            consequence(
                ui,
                "the rest stock comes from the earlier operations of this setup - generate those programs first",
            );
            prop_row_hint(
                ui,
                "Rest allowance",
                "grows the computed rest area outward so passes overlap the previous tool's cut",
                |ui| num_row(ui, u, &mut r.allowance),
            );
            // #2884: the planner's reading of the draft, before Apply.
            if let Some(why) =
                adaptive_rest_refusal_fields(r, method, blend_turns, corner_relief_on, tilted)
            {
                consequence(ui, &why);
            }
        }
    });
    if g.toggled {
        *rest = if armed { Some(seed()) } else { None };
    }
}