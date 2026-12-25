//! The operation page: the Plasma Profile's fields (#670) - the kerf,
//! compensation and cut direction on Geometry, the plate and the
//! controller's heights on Heights, the small-hole rule and the holding
//! tabs (#4585) on Passes, the
//! leads and the lead plan (#5107) on Lead in / Lead out, the feed and pierce delay on Feeds.
//! Every value edits the page draft; Apply rides the command history
//! (EditOperationParams, undoable). A blank (Auto) number is the
//! controller's: the CL carries none for it.
//!
//! Provenance: our own UI over our own plasma parameters (Hypertherm's
//! cut-direction guidance, the LinuxCNC Plasma Primer §13, Tormach's
//! 1300PL manual and PathPilot post guidelines); no vendor text.

use super::fields::*;
use camcraft_app::operation::{PlasmaComp, PlasmaOp};

const COMPS: [&str; 2] = ["In computer (offset path)", "In control (G41/G42)"];
const DIRS: [&str; 2] = ["Outer CW, holes CCW", "Reversed: outer CCW, holes CW"];

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let kind = params.kind();
    let OpParams::PlasmaProfile(p) = params else {
        return;
    };
    let PlasmaOp {
        clearance_z,
        top_z,
        bottom_z,
        kerf,
        comp,
        reversed,
        lead_in,
        lead_out,
        small_hole_dia,
        small_hole_feed,
        overburn,
        feed,
        pierce_height,
        cut_height,
        pierce_delay, picks: _, rules, tabs, leads, chain_overrides,
        finish,
    } = p;
    if tab == SEC_GEO {
        // #6888: the process's stated kerf (no tool needed); Auto still cuts
        // with the head's diameter.
        let kerf_seed = auto_seed(kind, AutoField::Kerf, SeedInputs::new());
        auto_opt(ui, "Kerf width", "Torch", kerf, "the torch's diameter", kerf_seed, |ui, v| num(ui, u, v));
        let mut ci = usize::from(*comp == PlasmaComp::Control);
        prop_row(ui, "Compensation", |ui| combo(ui, "plasma.comp", &mut ci, &COMPS));
        *comp = if ci == 1 { PlasmaComp::Control } else { PlasmaComp::Computer };
        let mut di = usize::from(*reversed);
        prop_row(ui, "Direction", |ui| combo(ui, "plasma.dir", &mut di, &DIRS));
        *reversed = di == 1;
        sketch_chain_overrides_closed_ui(ui, world, cx.op_src, chain_overrides);
        hint(ui, "pick the closed contours and open runs to cut; holes are cut before the outline that frees the part");
    }
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Clearance (torch off)", world, op_ctx.as_deref(), clearance_z, "plasma.clearance");
        height_editor(ui, "Top of plate", world, op_ctx.as_deref(), top_z, "plasma.top");
        height_editor(ui, "Bottom of plate", world, op_ctx.as_deref(), bottom_z, "plasma.bottom");
        auto_opt(ui, "Pierce height", "Controller", pierce_height, "set by the controller", auto_seed(kind, AutoField::PierceHeight, SeedInputs::new()), |ui, v| num(ui, u, v));
        auto_opt(ui, "Cut height", "Controller", cut_height, "set by the controller", auto_seed(kind, AutoField::CutHeight, SeedInputs::new()), |ui, v| num(ui, u, v));
        hint(ui, "one through-cut at the plate top - no depth steps; blank heights are the controller's material table");
    }
    if tab == SEC_PASSES {
        prop_row(ui, "Small hole below", |ui| num(ui, u, small_hole_dia));
        let shown = *small_hole_feed * 100.0;
        let mut pct = shown;
        prop_row(ui, "Small hole feed", |ui| num_unit(ui, &mut pct, "%"));
        // Written back only on an edit: a percent round trip must never
        // dirty the draft by a rounding ulp.
        if pct != shown {
            *small_hole_feed = pct / 100.0;
        }
        prop_row(ui, "Overburn", |ui| num(ui, u, overburn));
        hint(ui, "holes under this diameter (or 1.5x the plate) lead in from the centre, take no lead-out and cut at this share of the feed");
        super::sheet_tabs_page::tab_fields(ui, u, tabs);
        super::sheet_tabs_page::finish_fields(ui, u, finish, *comp == PlasmaComp::Control, "plasma");
        super::plasma_rules_page::pass_rows(ui, u, rules);
    }
    if tab == SEC_LEADS {
        prop_row(ui, "Lead-in length", |ui| num(ui, u, lead_in));
        prop_row(ui, "Lead-out length", |ui| num(ui, u, lead_out));
        hint(ui, "arcs on the scrap side; under G41/G42 straight leads, each longer than half the kerf");
        super::plasma_rules_page::lead_rows(ui, rules);
        super::sheet_leads_page::lead_plan_rows(ui, u, kind, "plasma", leads, *lead_in, *lead_out, super::sheet_leads_page::EDGE_TORCH);
    }
    if tab == SEC_FEEDS {
        auto_opt(ui, "Cut feed", "AutoFS", feed, "the material table's", auto_seed(kind, AutoField::CutFeed, SeedInputs::new()), |ui, v| num_feed(ui, u, v));
        auto_opt(ui, "Pierce delay", "AutoFS", pierce_delay, "the material table's", auto_seed(kind, AutoField::PierceDelay, SeedInputs::new()), |ui, v| num_unit(ui, v, "s"));
    }
}
