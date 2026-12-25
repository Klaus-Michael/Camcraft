//! The Pick holes row of the Drill, Bore and Thread Geometry tab (#6098):
//! one pick button that arms the viewport hole pick (`crate::hole_pick`).
//! Armed, a plain click on a hole's round wall or round edge puts that one
//! hole in the list, or takes a listed one out; each pick is one undo step.
//!
//! Provenance: our own UI over general CAM hole selection; no vendor
//! material or text.

use egui::Ui;

use crate::hole_pick::{PICK_HOLES, STOP_PICKING};
use crate::state::State;

use super::layout::hint;
use super::op_tabs::SEC_GEO;
use super::pick_button::pick_button;

/// Draw the row on the Geometry tab of a hole kind; other tabs and kinds
/// draw nothing and disarm the pick.
pub(super) fn row(ui: &mut Ui, state: &mut State, tab: usize) {
    // Leaving the Geometry tab (or the kind) stops the pick, so it is never
    // armed where its button is not drawn.
    if state.op_ui.picks.holes && (!state.section_shown(SEC_GEO) || !crate::hole_pick::takes(&state.op_ui.params)) {
        crate::hole_pick::disarm(state);
    }
    if tab != SEC_GEO || !crate::hole_pick::takes(&state.op_ui.params) {
        return;
    }
    let armed = state.op_ui.picks.holes;
    let label = if armed { STOP_PICKING } else { PICK_HOLES };
    let help = "click a hole's round wall or round edge in the viewport: a hole not in the list goes in, a listed hole comes out - one undo step each";
    if pick_button(ui, armed, label).on_hover_text(help).clicked() {
        crate::hole_pick::toggle(state);
    }
    if armed {
        hint(ui, "a click on no round hole of the source is refused by name");
    }
}
