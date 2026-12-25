//! The operation page: the Waterjet Profile's fields (#1883) - the
//! kerf, compensation, direction, open-run side and arc linearization
//! on Geometry, the sheet's heights on Heights, the tabs on Passes, the
//! leads and the lead plan (#5107) on Lead in / Lead out, the cut feed and the pierce and abrasive
//! dwell on Feeds. Standoff output is unavailable; posting refuses waterjet. Every
//! value edits the page draft; Apply rides the command history
//! (EditOperationParams, undoable).
//!
//! Provenance: our own UI over our own waterjet parameters (general
//! abrasive-waterjet practice, RS-274 / ISO 6983); no vendor text.

use super::fields::*;
use camcraft_app::operation::{JetLead, JetSide, WaterjetOp, waterjet_recipe};

const COMPS: [&str; 2] = ["In computer (offset path)", "In control"];
const DIRS: [&str; 2] = ["Outer CW, holes CCW", "Reversed: outer CCW, holes CW"];
const SIDES: [&str; 3] = ["On the centre line", "Left of travel", "Right of travel"];
const LEADS: [&str; 2] = ["Arc", "Straight"];

/// One line of the recipe's cut data, in the document's units (#6520).
pub(super) fn recipe_readout(r: &WaterjetOp, u: Unit) -> String {
    let kerf = r.kerf.map_or_else(|| "-".to_owned(), |k| format!("{} {}", units::len(k, u, 3), u.suffix()));
    format!(
        "feed {} {} · kerf {kerf} · pierce {:.2} s · abrasive delay {:.2} s",
        units::feed(r.feed, u),
        u.feed_suffix(),
        r.pierce_time,
        r.abrasive_delay
    )
}

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    // #6520: the cut data the toolpath and the post use, read through the
    // generator's own recipe lookup - never a page-side guess.
    let recipe = if tab == SEC_FEEDS {
        let _s = crate::frame_cost::span("ui/properties.op.fields.waterjet_recipe");
        cx.tool.and_then(|t| waterjet_recipe::in_use(world, op_ctx.as_deref(), cx.op_src, params, cx.tool_name, t))
    } else {
        None
    };
    let kind = params.kind();
    let OpParams::WaterjetProfile(p) = params else {
        return;
    };
    let WaterjetOp {
        clearance_z,
        top_z,
        bottom_z,
        kerf,
        control_comp,
        reversed,
        lead,
        lead_in,
        lead_out,
        open_side,
        tabs,
        feed,
        pierce_time,
        abrasive_delay,
        use_recipe,
        linearize, picks: _,
        finish,
        leads,
        rules: _,
    } = p;
    if tab == SEC_GEO {
        // #6888: the process's stated kerf (no tool needed); Auto still cuts
        // with the head's diameter.
        let kerf_seed = auto_seed(kind, AutoField::Kerf, SeedInputs::new());
        auto_opt(ui, "Kerf width", "Nozzle", kerf, "the nozzle's diameter", kerf_seed, |ui, v| num(ui, u, v));
        let mut ci = usize::from(*control_comp);
        prop_row(ui, "Compensation", |ui| combo(ui, "waterjet.comp", &mut ci, &COMPS));
        *control_comp = ci == 1;
        let mut di = usize::from(*reversed);
        prop_row(ui, "Direction", |ui| combo(ui, "waterjet.dir", &mut di, &DIRS));
        *reversed = di == 1;
        let mut si = match open_side {
            JetSide::Center => 0,
            JetSide::Left => 1,
            JetSide::Right => 2,
        };
        prop_row(ui, "Open run side", |ui| combo(ui, "waterjet.side", &mut si, &SIDES));
        *open_side = match si {
            1 => JetSide::Left,
            2 => JetSide::Right,
            _ => JetSide::Center,
        };
        let mut chords = linearize.is_some();
        check_row(ui, "Send arcs as lines", &mut chords);
        if chords {
            prop_row(ui, "Line tolerance", |ui| num(ui, u, linearize.get_or_insert(0.01)));
        } else {
            *linearize = None;
        }
        hint(ui, "pick the closed contours and open runs to cut; holes are cut before the outline that frees the part");
    }
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Clearance (jet off)", world, op_ctx.as_deref(), clearance_z, "waterjet.clearance");
        height_editor(ui, "Top of sheet", world, op_ctx.as_deref(), top_z, "waterjet.top");
        height_editor(ui, "Bottom of sheet", world, op_ctx.as_deref(), bottom_z, "waterjet.bottom");
        hint(ui, "one through-cut at the sheet top - no depth steps");
    }
    if tab == SEC_PASSES {
        super::sheet_tabs_page::tab_fields(ui, u, tabs);
        super::sheet_tabs_page::finish_fields(ui, u, finish, *control_comp, "waterjet");
    }
    if tab == SEC_LEADS {
        let mut li = usize::from(*lead == JetLead::Straight);
        prop_row(ui, "Lead shape", |ui| combo(ui, "waterjet.lead", &mut li, &LEADS));
        *lead = if li == 1 { JetLead::Straight } else { JetLead::Arc };
        hint(ui, "Straight cuts an Arc lead style as a perpendicular line; the other lead styles are cut as set");
        prop_row(ui, "Lead-in length", |ui| num(ui, u, lead_in));
        prop_row(ui, "Lead-out length", |ui| num(ui, u, lead_out));
        if *lead_in == 0.0 {
            consequence(ui, "zero lead-in can place a pierce at the part edge on the kerf ring");
        } else {
            hint(ui, "the pierce is made in the scrap; a lead with no room is shortened, and a tight hole is pierced at its centre");
        }
        super::sheet_leads_page::lead_plan_rows(ui, u, kind, "waterjet", leads, *lead_in, *lead_out, super::sheet_leads_page::EDGE_JET);
    }
    if tab == SEC_FEEDS {
        check_row(ui, "Use the nozzle's recipe", use_recipe);
        prop_row(ui, "Cut feed", |ui| num_feed(ui, u, feed));
        prop_row(ui, "Pierce time", |ui| num_unit(ui, pierce_time, "s"));
        prop_row(ui, "Abrasive delay", |ui| num_unit(ui, abrasive_delay, "s"));
        if *use_recipe {
            hint(ui, "the kerf, the cut feed and both dwells come from the nozzle's recipe for the stock material and the sheet thickness; these numbers apply when the recipe is off");
            match recipe {
                Some(Ok(r)) => {
                    prop_row(ui, "Cuts at (recipe)", |ui| {
                        super::layout::list_row_wrapped(ui, recipe_readout(&r, u));
                    });
                }
                Some(Err(why)) => {
                    consequence(ui, &why);
                }
                None => {}
            }
        } else {
            hint(ui, "state the cut data for the material and the sheet thickness from the nozzle's recipe");
        }
    }
}
