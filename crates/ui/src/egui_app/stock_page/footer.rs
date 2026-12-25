//! Issue #8276: the Stock page's fixed footer - Apply beside Close, and
//! a "Stock not applied" flag while the fields differ from the setup's
//! applied stock - plus a Close guard so unapplied edits are never
//! dropped without warning. Mirrors `wcs_footer` (#870).
//! Provenance: our own page law over our own stock command; no vendor
//! material consulted.

use egui::{RichText, Ui};

use camcraft_app::stock::StockShape;

use super::Applied;
use crate::state::{State, StockUi};

/// The flag shown beside the footer's buttons while edits are pending.
pub(in super::super) const NOT_APPLIED: &str = "Stock not applied";

fn eq_f64(a: f64, b: f64) -> bool {
    (a - b).abs().partial_cmp(&1e-9).is_some_and(|o| o.is_le())
}

fn stock_differs_from_default(d: &StockUi) -> bool {
    let def = StockUi::default();
    d.shape != def.shape
        || !eq_f64(d.dx, def.dx)
        || !eq_f64(d.dy, def.dy)
        || !eq_f64(d.dz, def.dz)
        || !eq_f64(d.diameter, def.diameter)
        || !eq_f64(d.height, def.height)
        || d.source != def.source
        || !eq_f64(d.x, def.x)
        || !eq_f64(d.y, def.y)
        || !eq_f64(d.z, def.z)
        || d.axis != def.axis
        || d.angles_deg.iter().zip(def.angles_deg).any(|(a, b)| !eq_f64(*a, b))
}

/// Returns `(pending_edits, can_apply)` for the active setup's stock.
/// When no stock entity exists yet, `can_apply` stays true so Apply can
/// create it from the defaults, while `pending_edits` tracks whether the
/// user edited any field away from `StockUi::default()`. `stock` is what
/// the page's body read this frame: no second name lookup.
fn status(d: &StockUi, stock: Option<&Applied>) -> (bool, bool) {
    let _span = crate::frame_cost::span("ui/properties.stock.pending");
    let Some((shape, place)) = stock else {
        return (stock_differs_from_default(d), true);
    };
    let shape_differs = match shape {
        StockShape::Box { dx, dy, dz } => {
            d.shape != 0 || !eq_f64(d.dx, *dx) || !eq_f64(d.dy, *dy) || !eq_f64(d.dz, *dz)
        }
        StockShape::Cylinder { diameter, height } => {
            d.shape != 1 || !eq_f64(d.diameter, *diameter) || !eq_f64(d.height, *height)
        }
        StockShape::FromModel { source } => d.shape != 2 || d.source != *source,
    };
    let loc_differs = match place {
        Some(loc) => {
            let moved = !eq_f64(d.x, loc.pos.x) || !eq_f64(d.y, loc.pos.y) || !eq_f64(d.z, loc.pos.z);
            let turned = match d.draft_rot() {
                Some(q) => {
                    let dot: f64 = q.iter().zip(loc.rot).map(|(a, b)| a * b).sum();
                    dot.abs().partial_cmp(&(1.0 - 1e-9)).is_none_or(|o| o.is_lt())
                }
                None => true,
            };
            moved || turned
        }
        None => true,
    };
    let pending = shape_differs || loc_differs;
    (pending, pending)
}

/// The footer row: Apply, Close (plus Discard when Close was pressed
/// with pending edits), and the pending flag. Returns whether the page
/// should close.
pub(in super::super) fn footer(ui: &mut Ui, state: &mut State, stock: Option<&Applied>) -> bool {
    let (waiting, can_apply) = status(&state.stock_ui, stock);
    if !waiting {
        state.stock_ui.close_ask = false;
    }
    let warn = super::super::colorvision::text_inks(ui, &state.session_prefs).warn;
    let mut close = false;
    let room = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width()).max(0.0);
    ui.allocate_ui(egui::vec2(room, 0.0), |ui| {
        ui.horizontal_wrapped(|ui| {
            if super::super::layout::button_enabled(ui, can_apply, "Apply").clicked() {
                super::apply(state);
            }
            if state.stock_ui.close_ask
                && super::super::layout::button(ui, "Discard")
                    .on_hover_text("Drop unapplied stock edits and close")
                    .clicked()
            {
                close = true;
            }
            if super::super::layout::button(ui, "Close").clicked() {
                if waiting {
                    state.stock_ui.close_ask = true;
                } else {
                    close = true;
                }
            }
            if waiting {
                ui.add(egui::Label::new(RichText::new(NOT_APPLIED).color(warn)).extend());
            }
        });
    });
    close
}
