//! The rotary kinds' radius heights in the viewport (#2774, #8007): on a
//! turned part a height is a RADIUS about the rotation axis, so the viewport
//! draws it as a see-through CYLINDER about that axis - the same line the
//! generators pose about - and never as a rectangle at a world Z.
//!
//! Two families: Rotary Contour, Parallel and Offset state up to four
//! radii that the tool TIP keeps (`operation::radial_fields`); Rotary Flow
//! and Guided store Clearance and Retract as heights that resolve to
//! BALL-CENTER radii (`operation::ball_center_fields`), and their name tags
//! say so. A slot of the first family that states no radius keeps the Z-plane
//! law, and its plane draws.
//!
//! The set follows the open operation's DRAFT parameters, like the height
//! planes beside it: spinning a radius walks its cylinder before Apply
//! commits it. A radius whose source or axis is not there draws nothing: the
//! panel row says why, and the gate refuses by name - the viewport never
//! draws a cylinder at a guessed radius.
//!
//! Provenance: our own display of the domain model's radius heights. No
//! vendor material consulted.

use std::sync::Arc;

use camcraft_app::operation::{self, OpParams};

use crate::egui_app::ground_ink::{Overlay, overlay};
use crate::height_memo::{self, RadialView};
use crate::interact::{self, CLEARANCE_RGB};
use crate::radial_cylinder::{self, Cylinder, Drawn};
use crate::state::State;

/// The four radial slots' names, in the order `radial_fields` returns them:
/// the names of the Z planes they stand in for.
const NAMES: [&str; 4] = ["Clearance", "Retract", "Top", "Bottom"];

/// The least distance a cylinder runs past each end of the stock, mm.
const MARGIN: f64 = 2.0;

/// The colour a slot wears: that of the Z plane it stands in for.
fn rgb_of(slot: usize) -> [f32; 3] {
    match slot {
        0 => CLEARANCE_RGB,
        1 => overlay(Overlay::Retract),
        2 => overlay(Overlay::Region),
        _ => overlay(Overlay::Cut),
    }
}

/// The place of a height's name in the panel's order.
pub(crate) fn slot_of(name: &str) -> usize {
    NAMES.iter().position(|n| *n == name).unwrap_or(NAMES.len())
}

/// Whether `params` states the height `name` as a radius, so that no flat
/// plane stands for it.
pub(crate) fn is_radius(params: &OpParams, name: &str) -> bool {
    let slot = slot_of(name);
    match operation::radial_fields(params) {
        Some(fields) => fields.get(slot).is_some_and(Option::is_some),
        None => slot < 2 && operation::ball_center_fields(params).is_some(),
    }
}

/// One radius height of the open draft, resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RadiusHeight {
    slot: usize,
    /// The radius about the axis, mm.
    pub radius: f64,
    /// The radius is the ball center's, not the tool tip's.
    pub ball_center: bool,
}

impl RadiusHeight {
    pub(crate) fn name(&self) -> &'static str {
        NAMES[self.slot.min(NAMES.len() - 1)]
    }

    pub(crate) fn rgb(&self) -> [f32; 3] {
        rgb_of(self.slot)
    }

    /// The name tag in the 3D view.
    fn tag(&self) -> &'static str {
        match (self.ball_center, self.slot) {
            (true, 0) => "Clearance (ball center)",
            (true, 1) => "Retract (ball center)",
            _ => self.name(),
        }
    }
}

/// The axis the open draft turns about, as its own kind judges it.
fn axis(state: &State) -> Option<RadialView> {
    let setup = interact::shown_setup(state);
    height_memo::radial_axis_of(&state.world, setup.as_deref(), &state.op_ui.src(), &state.op_ui.params)
}

/// The radius heights of the open operation, in the panel's order: the
/// numbers that generation moves to, through the same resolvers.
pub(crate) fn heights(state: &State) -> Vec<RadiusHeight> {
    if !crate::interact_heights::operation_shown(state) {
        return Vec::new();
    }
    let params = &state.op_ui.params;
    let mut out = Vec::new();
    if let Some((clearance, retract)) = operation::ball_center_fields(params) {
        let (setup, src) = (interact::shown_setup(state), state.op_ui.src());
        for (slot, h) in [Some(clearance), retract].into_iter().enumerate() {
            let radius = h.and_then(|h| height_memo::height(&state.world, setup.as_deref(), Some(&src), None, h).ok());
            out.extend(radius.map(|radius| RadiusHeight { slot, radius, ball_center: true }));
        }
    } else if let Some(fields) = operation::radial_fields(params).filter(|f| f.iter().any(Option::is_some))
        && let Some(view) = axis(state)
    {
        for (slot, h) in fields.into_iter().enumerate() {
            let radius = h.and_then(|h| operation::resolve_one(NAMES[slot], h, view.part_rho, view.stock_rho).ok());
            out.extend(radius.map(|radius| RadiusHeight { slot, radius, ball_center: false }));
        }
        // The links hop at the lower of the two (the generators' own `min`).
        if let [RadiusHeight { slot: 0, radius: clear, .. }, RadiusHeight { slot: 1, radius: hop, .. }, ..] = &mut out[..] {
            *hop = hop.min(*clear);
        }
    }
    out.retain(|h| h.radius.is_finite() && h.radius >= 0.0);
    out
}

/// The cylinders of [`heights`]: each about the judged axis, from one margin
/// before the setup stock's first station to one after its last (the model's
/// with no stock). No axis, or a zero radius, draws nothing.
fn cylinders(state: &State) -> Vec<(RadiusHeight, Cylinder)> {
    let heights = heights(state);
    if heights.is_empty() {
        return Vec::new();
    }
    let Some((view, (lo, hi))) = axis(state).and_then(|v| Some((v, v.span?))) else {
        return Vec::new();
    };
    let pad = crate::interact_heights::tool_pad(state).max(MARGIN);
    let about = |h: RadiusHeight| Cylinder {
        rgb: h.rgb(),
        radius: h.radius,
        on_axis: view.origin,
        dir: view.dir,
        span: (lo - pad, hi + pad),
    };
    heights.into_iter().filter(|h| h.radius > 0.0).map(|h| (h, about(h))).collect()
}

/// What the scene draws: the lines go to the overlay, the fill to the
/// region pass.
pub(crate) fn drawn(state: &State) -> Arc<Drawn> {
    radial_cylinder::drawn(cylinders(state).into_iter().map(|(_, c)| c).collect())
}

/// The name tags of the flat planes and of the cylinders. A cylinder's tag
/// stands at the screen-right edge of its end circles, as a plane's does at
/// its corners, and follows the camera.
pub(crate) fn height_labels(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 3], &'static str)> {
    let mut out = crate::height_marks::labels(state, aspect);
    let mvp = state.cam.mvp(aspect);
    out.extend(cylinders(state).into_iter().filter_map(|(h, c)| {
        let right = c
            .ends()
            .into_iter()
            .flatten()
            .filter_map(|p| interact::project_uv(&mvp, p))
            .max_by(|a, b| a[0].total_cmp(&b[0]))?;
        Some((right.map(|v| v.clamp(0.0, 1.0)), h.rgb(), h.tag()))
    }));
    out
}

#[cfg(test)]
#[path = "radial_view_tests.rs"]
mod tests;
