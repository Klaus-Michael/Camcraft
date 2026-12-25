//! The operation page: Rotary Guided's fields (#6463). The passes run
//! end to end along the rotation axis, steered by the picked guide
//! chains - the guides set the passes' direction and never bound the
//! area; the axial window does. The heights read as ball-centre radii
//! about the axis, like the Rotary Flow band's (`multiaxis_page.rs`,
//! which is at the 400-line law, so this kind has its own module).
//!
//! Provenance: our own UI over the operation parameter model
//! (`OpParams::RotaryGuided`, #6462); no vendor material or text.

use super::fields::*;
use camcraft_app::multiaxis::RotaryLead;

/// The axial window a freshly armed group seeds, in mm from the work
/// offset origin along the axis.
const WINDOW_SEED: [f64; 2] = [-10.0, 10.0];

/// The tangential lead radius a freshly armed group seeds, mm.
const LEAD_SEED: f64 = 2.0;

/// #7471: the close of this kind's stepdown hint - what its ladder needs.
const STEPDOWN_NEEDS: &str =
    "Needs the setup's stock, a centre-cutting ball (each span is entered by a plunge along the radius) and the tangential lead off; the levels skip the \"Do not touch\" items as the finishing pass does";

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let kind = params.kind();
    let OpParams::RotaryGuided {
        tolerance,
        stepover,
        clearance_z,
        retract_z,
        feed,
        plunge_feed,
        climb,
        lateral_shift,
        stock_to_leave,
        stepdown,
        max_passes,
        axial_window,
        lead_deg,
        lag_deg,
        max_tilt_deg: _,
        pass_lead,
        stated_axis,
    } = params
    else {
        return;
    };
    if tab == SEC_HEIGHTS {
        radius_editor(ui, "Clearance radius", world, op_ctx.as_deref(), clearance_z, "rotary_guided.clearance");
        hint(ui, "a ball-center radius about the rotation axis: the program opens, links between passes and exits on that cylinder");
        group(ui, LEVELS, None, |ui| {
            retract_radius_hop(ui, world, op_ctx.as_deref(), retract_z, clearance_z, "rotary_guided.retract");
        });
    }
    if tab == SEC_PASSES {
        rotary_stated_axis_editor(ui, stated_axis);
        // #8249: the same choice as Rotary Flow's, with Tilt held off.
        let r = super::off_tip::Rows { lead: lead_deg, lag: lag_deg, max_tilt: None, shift: lateral_shift };
        super::off_tip::rows(ui, u, "rg_offtip", r, Some(super::off_tip::GUIDED_NO_TILT));
        super::rotary_page::leave_row(ui, u, stock_to_leave);
        super::rotary_page::stepdown_rows(ui, u, kind, stepdown, max_passes, STEPDOWN_NEEDS);
        auto_opt(ui, "Stepover", "Auto", stepover, "scallop law", auto_seed(kind, AutoField::Stepover, SeedInputs::new().tolerance(*tolerance)), |ui, s| {
            num(ui, u, s)
        });
        hint(ui, "Auto: from cusp height and tool by the scallop law. Stated: the largest distance between neighbouring passes' ball centres, at every station; the passes are spaced unevenly");
        prop_row(ui, "Cusp height", |ui| num(ui, u, tolerance));
        hint(ui, "surface finish: the highest ridge left between adjacent passes, by the scallop law");
        hint(ui, "the guides steer, they do not bound: the passes follow the picked guide chains' twist and cover the whole part along the axis (or the axial window), all the way round. Picks that share an end join into one guide; the Geometry tab names them Guide 1, Guide 2, ...");
        axial_window_editor(ui, u, axial_window);
    }
    if tab == SEC_LEADS {
        pass_lead_editor(ui, u, pass_lead);
    }
    if tab == SEC_FEEDS {
        prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
        prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
        check_row(ui, "Climb milling", climb);
        hint(ui, "every pass cuts the same way along the axis and returns on a link, so climb or conventional holds pass after pass");
    }
}

/// The tangential lead (#6762 part 2; Rotary Flow's too, part 1b): a
/// group armed by its checkbox, then its radius. Off is the radial
/// plunge and lift.
pub(super) fn pass_lead_editor(ui: &mut Ui, u: Unit, lead: &mut RotaryLead) {
    let mut armed = lead.radius().is_some();
    let g = group(ui, "Tangential lead", Some(&mut armed), |ui| {
        if let RotaryLead::Tangential { radius } = lead {
            prop_row(ui, "Radius", |ui| num(ui, u, radius));
        }
    });
    if g.toggled {
        *lead = if armed { RotaryLead::Tangential { radius: LEAD_SEED } } else { RotaryLead::None };
    }
    hint(ui, "each pass a lift joins enters along a half circle that meets it moving along it, and leaves along the mirrored one, so no plunge or lift marks the finished surface. The tool holds its pose through the lead. A lead that does not fit under the retract radius, or would touch the part, is left out: that pass keeps its plunge or lift, and the notes say which and why. Off: the radial plunge and lift");
}

/// The axial window: a group armed by its checkbox, then the two ends
/// in mm along the axis from the work offset origin. Off machines the
/// whole part along the axis.
fn axial_window_editor(ui: &mut Ui, u: Unit, w: &mut Option<[f64; 2]>) {
    let mut armed = w.is_some();
    let g = group(ui, "Axial window", Some(&mut armed), |ui| {
        if let Some(ends) = w.as_mut() {
            prop_row(ui, "From", |ui| num(ui, u, &mut ends[0]));
            prop_row(ui, "To", |ui| num(ui, u, &mut ends[1]));
        }
    });
    if g.toggled {
        *w = armed.then_some(WINDOW_SEED);
    }
    hint(ui, "along the axis from the work offset origin; From must come before To. Off: the whole part along the axis");
}

/// #7308: the first line of the Geometry tab's Selection group on this
/// kind. A guide runs along the part in the direction the passes go; an
/// end loop or rim goes round the part and is Rotary Flow's pick (a side
/// of its band), which the twist law refuses by name
/// (`rotary_guided_twist::read_guide`). The line says so before the pick.
pub(crate) const PICK_LINE: &str =
    "Pick the guides: edges that run along the part in the direction the passes go - not an end loop or rim (Rotary Flow takes those)";

/// The pick line's hover tip: what a guide is, why an end loop is
/// refused, how pieces join, and when a tangent seam (#6582) can be
/// picked.
pub(crate) fn pick_tip() -> String {
    format!(
        "A guide is an edge chain that runs one way along the rotation axis, in the direction the passes travel: \
         a flute edge, a crease or a seam along the bar. Each pass follows the twist of the guides from one end of the part to the other.\n\
         An end loop or a rim goes round the part and turns back along the axis, so Rotary Guided refuses it by name. \
         Rotary Flow takes those: its picks are the two sides of a band.\n\
         Pieces that share an end join into one guide (Guide 1, Guide 2, ...): {} adds a piece.\n\
         A tangent seam of a STEP model (where a fillet meets a wall) can be picked only when the model has its B-rep face table. \
         If the seam does not light up, import the model again.",
        crate::shortcut_keys::chord("click")
    )
}

/// The pick line with its tip, for a Rotary Guided operation only.
pub(super) fn pick_row(ui: &mut Ui, params: &OpParams) -> Option<egui::Response> {
    matches!(params, OpParams::RotaryGuided { .. })
        .then(|| super::layout::list_row_wrapped(ui, egui::RichText::new(PICK_LINE)).on_hover_text(pick_tip()))
}

// #7471: the Passes tab's stepdown rows, pinned beside the page (the
// shared tests root is at the 400-line law).
#[cfg(test)]
#[path = "tests/rotary_guided_stepdown_page.rs"]
mod stepdown_page_tests;

/// Rotary Flow's link style row (#5084, #5584), moved verbatim out of
/// `multiaxis_page.rs` (the 400-line law); it sits here beside the
/// shared lead editor since #8249 retired `rotary_flow_lean.rs`.
pub(super) fn link_style_row(ui: &mut Ui, link_style: &mut camcraft_app::multiaxis::RotaryLinkStyle) {
    let mut link_idx = match link_style {
        camcraft_app::multiaxis::RotaryLinkStyle::Lift => 0,
        camcraft_app::multiaxis::RotaryLinkStyle::Spiral => 1,
        camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap => 2,
    };
    let before_link = link_idx;
    prop_row(ui, "Link style", |ui| {
        combo(ui, "rf_linkstyle", &mut link_idx, &["Lift", "Spiral", "Spiral lap"])
    });
    if link_idx != before_link {
        *link_style = match link_idx {
            1 => camcraft_app::multiaxis::RotaryLinkStyle::Spiral,
            2 => camcraft_app::multiaxis::RotaryLinkStyle::SpiralLap,
            _ => camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        };
    }
    hint(ui, "Lift: every pass retracts onto the link cylinder and steps over, as always. Spiral: the tool stays in the cut - on a full band (both edges closed loops within the stepover) one continuous spiral advances one stepover per revolution, entering on the first edge and leaving on the second; on an open pair one ramp on the band surface advances one stepover per lap, and where the surface cannot certify the crossing, the Lift hop stands. Spiral lap: the lap+link ramp kept selectable, even on a full band. Refused on a machine whose C travel is limited (no link to unwind the C at)");
}
