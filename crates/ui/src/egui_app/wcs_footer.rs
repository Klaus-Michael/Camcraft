//! Issue #870: the WCS page's fixed footer - Set origin beside Close, and an "Origin not applied" flag while the fields differ from the placed WCS - and the header line that says where the origin is in words; our own page law, specced from a user's first-cut report (they cut air, then hunted for the button that applies the origin), no vendor material consulted.

use egui::{RichText, Ui};

use camcraft_app::geometry::quat_from_euler;
use camcraft_app::geometry::IDENTITY_Q;
use camcraft_app::{model, setup, units};

use crate::state::State;

/// The flag shown beside the footer's buttons while edits are pending.
pub(super) const NOT_APPLIED: &str = "Origin not applied";

/// The header line: "G54 origin: top of stock, front-left corner - the
/// program's zero point" (#2501: plain words, no coordinate notation).
pub(super) fn origin_line(ui: &mut Ui, state: &State) {
    ui.label(RichText::new(origin_text(state)).strong());
}

pub(super) fn origin_text(state: &State) -> String {
    let active = setup::active(&state.world);
    let label = setup::wcs_label(&state.world, active.as_deref());
    let u = state.units();
    let words = crate::stock_corner_cache::origin_words(state, active.as_deref(), u, &|v| units::len(v, u, 2));
    format!("{label} origin: {words} - the program's zero point")
}

/// Whether the page's fields hold edits the placed WCS does not carry
/// yet. An unplaced WCS sits at the world origin, square.
pub(super) fn pending(state: &State) -> bool {
    let active = setup::active(&state.world);
    let placed = setup::wcs_entity(&state.world, active.as_deref()).and_then(|e| model::transform_of(&state.world, &e));
    let (pos, rot) = placed.map_or(([0.0; 3], IDENTITY_Q), |l| ([l.pos.x, l.pos.y, l.pos.z], l.rot));
    let d = &state.wcs_ui;
    // A non-finite draft counts as pending: it is not what is placed.
    let moved = [d.x, d.y, d.z].iter().zip(pos).any(|(a, b)| (a - b).abs().partial_cmp(&1e-9).is_none_or(|o| o.is_gt()));
    // Compared as rotations, not as angle triples: two triples can name
    // one rotation (yaw 180 and -180).
    let q = quat_from_euler(d.roll_deg.to_radians(), d.pitch_deg.to_radians(), d.yaw_deg.to_radians());
    let dot: f64 = q.iter().zip(rot).map(|(a, b)| a * b).sum();
    let turned = dot.abs().partial_cmp(&(1.0 - 1e-9)).is_none_or(|o| o.is_lt());
    moved || turned
}

/// The footer row: Set origin, Close, and the pending flag. Returns
/// whether Close was clicked. #2501: Set origin is live only while an
/// edit is pending (a click with none queued an empty undo step), and the
/// row wraps in a narrow pane so the flag is never cut at its edge.
pub(super) fn footer(ui: &mut Ui, state: &mut State) -> bool {
    let waiting = pending(state);
    let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
    let mut close = false;
    // The page body can be laid out wider than the pane (the pane clips
    // it), so the row wraps at the pane's visible edge, not at the body's.
    let room = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width()).max(0.0);
    ui.allocate_ui(egui::vec2(room, 0.0), |ui| {
        ui.horizontal_wrapped(|ui| {
            if super::layout::button_enabled(ui, waiting, "Set origin").clicked() {
                super::wcs_page::apply_wcs_drafts(state);
            }
            close = super::layout::button(ui, "Close").clicked();
            if waiting {
                // Whole, on the next row when it does not fit this one.
                ui.add(egui::Label::new(RichText::new(NOT_APPLIED).color(warn)).extend());
            }
        });
    });
    close
}

/// Non-blocking Bake-mode warning when the active setup's WCS is turned about Z (#6771).
pub(super) fn bake_yaw_warning(ui: &mut Ui, state: &State, active: Option<&str>) {
    let _span = crate::frame_cost::span("ui/properties.wcs.bake_warning");
    if let Some(msg) =
        camcraft_app::posting::bake_yaw_setup_warning(&state.world, active, None, None, None)
    {
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        ui.label(RichText::new(msg).small().color(warn));
    }
}
