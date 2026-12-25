//! The Drill Geometry tab's head and depth summary (#6370): the selected-hole
//! count with Detect holes beside it, and the deepest tip Z the posted program
//! cuts with the floor, break-through basis and point extension behind it.
//! The numbers come from `crate::frame_cache::drill_tip_cache` (the generator's own depth
//! rule, cached on the draft's inputs). Provenance: our own UI over the
//! motion kernel's drill depth rule; no vendor material.
//! #7909: the Z values are in the frame of the height rows
//! (`heights_row::program_z`), so the tip is the Z the post writes.

use super::super::fields::{State, Ui, Unit, button, field, hint, list_row};
use crate::frame_cache::drill_tip_cache::{TipInput, TipLines};
use camcraft_app::machine::Kind;
use camcraft_app::operation::OpParams;
use camcraft_app::setup_mount;
use camcraft_app::tools::Tool;
use std::sync::Arc;

/// The cached summary lines of the open Drill draft, only on its Geometry tab.
pub(in crate::egui_app) fn cached(
    state: &mut State,
    tab: usize,
    op_ctx: Option<&str>,
    tool: Option<&Tool>,
    u: Unit,
) -> Option<Arc<TipLines>> {
    let OpParams::Drill { cycle, bottom_z, holes, cross, break_through, break_through_from, .. } = &state.op_ui.params else {
        return None;
    };
    if tab != super::super::op_tabs::SEC_GEO {
        return None;
    }
    let input = TipInput {
        holes,
        cross_empty: cross.is_empty(),
        bottom_set: bottom_z.is_some(),
        lathe: setup_mount::kind_of_setup(&state.world, op_ctx) == Kind::Lathe,
        cycle: *cycle,
        tool,
        break_through: *break_through,
        from: *break_through_from,
    };
    let world = &state.world;
    let to_program = |z: f64| super::super::heights_row::program_z(world, op_ctx, z);
    state.frame_cache.drill_tip.read(&input, u, &to_program)
}

/// The Holes field head: the count of listed holes, with Detect holes beside
/// it. Sets `detect` when the button is clicked (one recognize pass per click).
pub(super) fn head(ui: &mut Ui, count: usize, detect: &mut bool) {
    field(ui, "Holes");
    ui.horizontal(|ui| {
        list_row(ui, count_text(count));
        if button(ui, "Detect holes").clicked() {
            *detect = true;
        }
    });
}

/// "Selected holes: N".
pub(in crate::egui_app) fn count_text(count: usize) -> String {
    format!("Selected holes: {count}")
}

/// Draw the summary above the hole list, so it shows without a scroll.
pub(super) fn rows(ui: &mut Ui, lines: Option<&TipLines>) {
    let Some(l) = lines else { return };
    list_row(ui, l.tip.as_str());
    hint(ui, &l.detail);
    if l.claim {
        hint(ui, "the deepest hole the program cuts; the tip Z is the Z the posted drill cycle reaches");
    } else {
        // #7909: world Z, said as the height rows say it.
        hint(ui, &format!("the deepest hole the program cuts; {}", super::super::heights_row::NO_CLAIM));
    }
}

#[cfg(test)]
#[path = "tip_frame_tests.rs"]
mod tip_frame_tests;
