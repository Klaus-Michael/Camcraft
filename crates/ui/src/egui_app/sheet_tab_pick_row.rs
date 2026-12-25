//! The Pick tabs row of the Plasma, Laser and Waterjet Profile Passes tab
//! (#5319): one pick button under the tabs rows that arms the viewport
//! tab pick (`crate::sheet_tab_pick`). Armed, a click on an automatic tab
//! suppresses it and a click on the profile's edge places a manual tab;
//! each pick is one undo step.
//!
//! Provenance: our own UI over general sheet-cutting practice (tabs hold
//! a part in the skeleton); no vendor material or text.

use egui::Ui;

use crate::sheet_tab_pick::{PICK_TABS, STOP_PICKING_TABS};
use crate::state::State;

use super::super::layout::{consequence, hint};
use super::super::op_tabs::SEC_PASSES;
use super::super::pick_button::pick_button;

/// Draw the row on the Passes tab of a sheet profile with tabs on; other
/// tabs and kinds draw nothing and disarm the pick.
pub(super) fn row(ui: &mut Ui, state: &mut State, tab: usize) {
    let takes = crate::sheet_tab_pick::takes(&state.op_ui.params);
    // Leaving the Passes tab (or tabs, or the kind) stops the pick, so it
    // is never armed where its button is not drawn.
    if state.op_ui.picks.sheet_tabs && (!state.section_shown(SEC_PASSES) || !takes) {
        crate::sheet_tab_pick::disarm(state);
    }
    if tab != SEC_PASSES || !takes {
        return;
    }
    let armed = state.op_ui.picks.sheet_tabs;
    let label = if armed { STOP_PICKING_TABS } else { PICK_TABS };
    let help = "click an automatic tab in the viewport to suppress it, or the profile's edge to place a manual tab there - one undo step each";
    if pick_button(ui, armed, label).on_hover_text(help).clicked() {
        crate::sheet_tab_pick::toggle(state);
    }
    if armed {
        hint(ui, "a click off every contour, or on top of another tab, is refused by name and changes nothing");
    }
    if let Some(Err(why)) = crate::sheet_tab_pick::view(state) {
        consequence(ui, &why);
    }
}
