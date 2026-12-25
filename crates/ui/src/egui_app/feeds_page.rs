//! The operation page's "Cutting data" group on the Feeds tab (M13.2):
//! the material in force (read only, from the Stock page), the op tool's edge material and
//! flute count, and the "Suggest feeds & speeds" readout with its one
//! explicit Apply. Every write is a command -
//! `ChangeTool`, `ApplyCuttingData` - so undo puts each back; nothing
//! here overwrites a number on its own, and the Apply waits until the
//! page's own draft is applied (a suggestion never clobbers typing).
//!
//! Provenance: our own UI over the handbook formulas in
//! `camcraft_tools::cutting` (public sources named there); no vendor
//! material or text.

use egui::Ui;

use camcraft_app::cutting;
use camcraft_app::model;
use camcraft_app::tools::ToolMaterial;
use camcraft_app::units;

use super::fields::combo;
use super::layout::{button_enabled, group, hint, list_row, list_row_wrapped, prop_row, prop_row_hint};
use crate::state::{CommandKind, State};

/// The flute counts the combo offers (a stated odd count outside it is
/// shown as its own row, never rewritten).
const FLUTES: [u32; 7] = [1, 2, 3, 4, 5, 6, 8];

/// Draw the group for the operation `name` (the live one; a page whose
/// op is gone draws nothing).
pub(super) fn cutting_group(ui: &mut Ui, state: &mut State, name: &str) {
    let Some(op) = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e))
    else {
        return;
    };
    group(ui, "Cutting data", None, |ui| body(ui, state, name, &op));
}

fn body(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    let u = state.units();
    // #8143: the material is the setup's, read only. The Stock page states it
    // (the document's material speaks where the stock states none).
    let line = camcraft_app::stock_material::in_force_line(&state.world, op.setup.as_deref());
    prop_row_hint(ui, "Material", "the material in force for this operation's setup: its stock's, else the document's", |ui| {
        list_row_wrapped(ui, line)
    });
    if button_enabled(ui, true, "Open Stock page").on_hover_text("state the workpiece material on this setup's stock").clicked() {
        match camcraft_app::setup::effective(&state.world, op.setup.as_deref()) {
            Some(s) => super::browser_pane::click(state, super::browser_tree::Leaf::Stock(s)),
            None => crate::actions::target(state, crate::state::UiTarget::Stock),
        }
    }

    // The op's tool: edge material and flutes, edited through ChangeTool
    // (the tool is shared by every op that names it - the hover says so).
    let tool_name = op.tool.clone();
    if let Some(tool) = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t)) {
        let tm_names = ["Not stated", ToolMaterial::Hss.label(), ToolMaterial::Carbide.label()];
        let mut tm_idx = tool.tool_material.map_or(0, |m| m as usize + 1);
        prop_row_hint(ui, "Tool material", &format!("edits tool '{tool_name}' - every operation using it"), |ui| {
            combo(ui, "cut.tool_material", &mut tm_idx, &tm_names)
        });
        let tm = tm_idx.checked_sub(1).and_then(|i| ToolMaterial::ALL.get(i).copied());
        // A combo, not a drag: one discrete pick is one command.
        let mut z_idx = tool.flutes.and_then(|z| FLUTES.iter().position(|f| *f == z)).map_or(0, |i| i + 1);
        let z_names: Vec<String> = std::iter::once("Not stated".to_owned())
            .chain(FLUTES.iter().map(u32::to_string))
            .chain(tool.flutes.filter(|z| !FLUTES.contains(z)).map(|z| z.to_string()))
            .collect();
        if tool.flutes.is_some_and(|z| !FLUTES.contains(&z)) {
            z_idx = z_names.len() - 1;
        }
        let z_refs: Vec<&str> = z_names.iter().map(String::as_str).collect();
        prop_row(ui, "Flutes", |ui| combo(ui, "cut.flutes", &mut z_idx, &z_refs));
        let flutes = match z_idx {
            0 => None,
            i => z_names.get(i).and_then(|n| n.parse::<u32>().ok()),
        };
        if tm != tool.tool_material || flutes != tool.flutes {
            state.pending.push_back(CommandKind::ChangeTool {
                name: tool_name.clone(),
                tool: camcraft_app::tools::Tool { tool_material: tm, flutes, ..tool.clone() },
            });
        } else {
            // #225: the spindle speed, editable as rpm or surface speed.
            // (Skipped on a frame that already queued a tool change, so
            // two ChangeTools never race on one tool.)
            super::spindle_row::row(ui, state, &tool_name, &tool, op);
            // #8143: the speed that posts, not the tool's own, is what the op row names.
            let posted = camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool);
            super::spindle_row::op_row(ui, state, name, op, &camcraft_app::tools::Tool { rpm: posted, ..tool.clone() });
            for note in cutting::spindle_override_notes(&state.world, op, &tool) {
                hint(ui, &note);
            }
            // Vc and fz of this operation read the speed it runs at: its
            // own spindle speed when set (#5172), else the tool's.
            let op_tool = camcraft_app::tools::Tool { rpm: op.spindle_rpm.unwrap_or_else(|| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool)), ..tool.clone() };
            op_chip_load_rows(ui, state, &op_tool, u);
        }
    }

    // The suggestion readout, then the one explicit Apply.
    match cutting::suggest(&state.world, name) {
        Err(why) => {
            list_row(ui, egui::RichText::new(format!("No suggestion: {why}")).weak());
        }
        Ok(s) => {
            let thin = s.thinning.map_or(String::new(), |f| {
                format!(", feed raised x{:.2} for radial chip thinning (hex = fz sin phi)", 1.0 / f)
            });
            // #891: a turning suggestion speaks surface speed and feed
            // per REV, read at the stock's swing diameter.
            // #897: a drill suggestion speaks feed per REV too, read at
            // the diameter that bears the chip.
            let per_rev_at = s.turning.map(|t| t.diameter).or(s.hole.map(|h| h.diameter));
            let readout = match per_rev_at {
                Some(dia) => format!(
                    "Vc {:.0} m/min · f {} {}/rev at Ø {} {}",
                    s.vc,
                    units::len(s.fz, u, 3),
                    u.suffix(),
                    units::len(dia, u, 1),
                    u.suffix()
                ),
                None => format!("Vc {:.0} m/min · fz {} {}", s.vc, units::len(s.fz, u, 3), u.suffix()),
            };
            prop_row_hint(
                ui,
                "Suggested",
                &format!("{} ({}){thin}", s.material.label(), s.tool_material.label()),
                |ui| list_row_wrapped(ui, readout),
            );
            // #897: a Drill op's feed is read by reference first, so no frame clones its hole list.
            let feed_now = camcraft_app::cutting_hole::hole_feed(&op.params)
                .or_else(|| cutting::feed_of(&op.params))
                .or_else(|| {
                    let mut q = op.params.clone();
                    camcraft_app::cutting_turn::turn_feeds_mut(&mut q).map(|(f, _)| *f)
                })
                .unwrap_or(0.0);
            let tool_now = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t));
            let rpm_now = op.spindle_rpm.unwrap_or_else(|| tool_now.as_ref().map_or(0.0, |t| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), t)));
            // #5172: an operation that states its own spindle speed does not
            // write the shared tool, so a tool whose Vc still differs is not
            // a reason to offer Apply again. The feed and the rpm still have
            // to match.
            let data_same = op.spindle_rpm.is_some()
                || s.turning.is_none()
                || tool_now.and_then(|t| t.turning).is_some_and(|d| d.vc == s.vc && d.feed_per_rev == s.fz);
            // #7529: a suggestion row says what it is. "Spindle" and "Feed"
            // here repeated the group's own "Spindle speed" and "Feed" rows,
            // so two rows of one group carried one label; a reader of the
            // pane and a screen reader could not tell them apart.
            prop_row(ui, "Suggested spindle speed", |ui| list_row_wrapped(ui, format!("{rpm_now:.0} -> {:.0} rpm", s.rpm)));
            prop_row(ui, "Suggested feed", |ui| list_row_wrapped(ui, format!("{} -> {}", units::feed(feed_now, u), units::feed(s.feed, u))));
            for n in &s.notes {
                hint(ui, n);
            }
            let dirty = op.params != state.op_ui.params || op.area != state.op_ui.area;
            let same = data_same && (feed_now - s.feed).abs() < 1e-9 && (rpm_now - s.rpm).abs() < 1e-9;
            let why = if dirty {
                Some("apply or revert the page's own edits first - a suggestion never overwrites typing")
            } else if same {
                Some("the operation already runs the suggestion")
            } else {
                None
            };
            let mut ok = button_enabled(ui, !dirty && !same, "Apply suggestion")
                .on_hover_text("write the suggested spindle and feed (one undoable command)");
            if let Some(w) = why {
                ok = ok.on_disabled_hover_text(w);
            }
            if ok.clicked() {
                state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
            }
        }
    }
}

fn op_chip_load_rows(ui: &mut Ui, state: &mut State, tool: &camcraft_app::tools::Tool, u: units::Unit) {
    use super::tool_library_dialog::{recipes_derived, recipes_fill, recipes_speeds};
    let vc_line = recipes_fill::surface_speed(tool.diameter, tool.rpm).map_or_else(
        || "not stated (needs tool diameter and spindle rpm)".to_owned(),
        |vc| recipes_derived::vc_text(vc, u),
    );
    prop_row(ui, "Surface speed (Vc)", |ui| list_row(ui, vc_line));
    let refusal = recipes_speeds::fz_refusal(tool.rpm, tool.flutes);
    let (prec, speed) = match u {
        units::Unit::Millimeters => (3, 0.001),
        units::Unit::Inches => (4, 0.0001),
    };
    if let Some(feed_mut) = cutting::feed_mut(&mut state.op_ui.params) {
        let fz = recipes_fill::feed_per_tooth(*feed_mut, tool.rpm, tool.flutes).unwrap_or_default();
        let line = if let Some(why) = refusal {
            why.to_owned()
        } else {
            format!("{} per tooth (edits cutting feed)", recipes_derived::fz_text(fz, u))
        };
        prop_row(ui, "Feed per tooth (fz)", |ui| {
            if let Some(v) = recipes_speeds::field(
                ui,
                recipes_speeds::fz_display(fz, u),
                recipes_speeds::fz_suffix(u),
                prec,
                speed,
                refusal,
                "Feed per tooth (fz)",
                &line,
            ) && let Ok(f) = recipes_speeds::feed_for(recipes_speeds::fz_metric(v, u), tool.rpm, tool.flutes)
            {
                *feed_mut = f;
            }
        });
    }
    if let Some(plunge_mut) = plunge_feed_mut(&mut state.op_ui.params) {
        let pfz = recipes_fill::feed_per_tooth(*plunge_mut, tool.rpm, tool.flutes).unwrap_or_default();
        let line = if let Some(why) = refusal {
            why.to_owned()
        } else {
            format!("{} per tooth (edits plunge feed)", recipes_derived::fz_text(pfz, u))
        };
        prop_row(ui, "Plunge fz", |ui| {
            if let Some(v) = recipes_speeds::field(
                ui,
                recipes_speeds::fz_display(pfz, u),
                recipes_speeds::fz_suffix(u),
                prec,
                speed,
                refusal,
                "Plunge fz",
                &line,
            ) && let Ok(f) = recipes_speeds::feed_for(recipes_speeds::fz_metric(v, u), tool.rpm, tool.flutes)
            {
                *plunge_mut = f;
            }
        });
    }
}

fn plunge_feed_mut(p: &mut camcraft_app::operation::OpParams) -> Option<&mut f64> {
    use camcraft_app::operation::OpParams;
    match p {
        OpParams::Face { plunge_feed, .. }
        | OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::VCarve { plunge_feed, .. }
        | OpParams::Engrave { plunge_feed, .. }
        | OpParams::Chamfer2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Trace { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::Finish3D { plunge_feed, .. }
        | OpParams::Deburr { plunge_feed, .. }
        | OpParams::MultiAxisDeburr { plunge_feed, .. }
        | OpParams::Contour5D { plunge_feed, .. }
        | OpParams::Parallel5D { plunge_feed, .. }
        | OpParams::Swarf { plunge_feed, .. }
        | OpParams::AdvancedSwarf { plunge_feed, .. }
        | OpParams::RotaryContour { plunge_feed, .. }
        | OpParams::RotaryParallel { plunge_feed, .. }
        | OpParams::RotaryOffset { plunge_feed, .. }
        | OpParams::MultiAxisRough { plunge_feed, .. }
        | OpParams::Flow5D { plunge_feed, .. }
        | OpParams::MultiAxisContour { plunge_feed, .. }
        | OpParams::RotaryFlow { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. }
        | OpParams::Drill { plunge_feed, .. } => Some(plunge_feed),
        _ => None,
    }
}

#[cfg(test)]
#[path = "feeds_page_tests.rs"]
mod tests;
