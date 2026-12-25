//! The setup's Tool list page, laid out like the WCS page (#1440, after
//! #739): titled groups - the tools the setup uses, the time and travel
//! readout, the exports - with the readout as a real table instead of
//! space-padded text lines. Read-only by law: tools live in the Tool
//! Library and operations pick them (M3.2 stage C), so the only writes
//! here are the Properties navigation and the export dialogs;
//! nothing new is a command and no project field changes.
//!
//! #5960: both tables are the SolidCraft kit's table (`table_custom`,
//! its heads, rows and cells).
//!
//! Provenance: the arithmetic is `camcraft_app::tool_list` (handbook
//! time = distance / rate); the layout is our own over the `layout` form
//! helpers and the SolidCraft kit's table; no vendor material.

use egui::{RichText, Ui};

use camcraft_app::tool_list::TOOL_CHANGE_S;
use camcraft_app::{model, op_time, tool_numbers};

use crate::state::State;
use camcraft_app::units;

use solidcraft_ui_kit::{Button, Column, Text, table_custom};

use super::kit_table::{Face, button_width, cell_width, revealed};
use super::layout::group;
use super::panes::kind_name;

pub(super) fn tool_list_page(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    group(ui, "Tools in this setup", None, |ui| {
        tool_table(ui, state, ctx)
    });
    group(ui, "Time and travel", None, |ui| readout(ui, state, ctx));
    // The export rows keep their own widgets: `browser_files::button`
    // (#1438) routes each through the browser build's refusal, which an
    // equal-width `even_row` cannot carry.
    group(ui, "Export", None, |ui| {
        super::setup_post_page::tool_list_export(ui, state, ctx);
        super::setup_post_page::sheet_report_export(ui, state, ctx);
        super::pages::sheet_footer(ui, state);
    });
}

/// The heads of the time and travel readout.
/// #6108: cut and rapid minutes apart, so air time is visible.
const READOUT_HEADS: [&str; 8] = ["Tool", "Ops", "Changes", "Cut", "Rapid", "Cut (min)", "Rapid (min)", "Est (min)"];
/// The heads of the tools table; the last column holds Edit and shows no
/// head (its name is for automation).
const TOOL_HEADS: [&str; 5] = ["T", "Tool", "Size", "Ops", "Actions"];
/// The button that opens a tool in Properties.
const EDIT: &str = "Edit";

/// A fixed column as wide as its head and its widest cell.
fn fixed<'a>(ui: &Ui, head: &'a str, cells: &[String]) -> Column<'a> {
    let w = cell_width(ui, cells.iter().map(String::as_str), Face::Cell);
    Column::new(head, 0.0).min_content_width(w)
}

/// One cell's text in the kit's cell style.
fn text(ui: &mut Ui, value: &str) -> egui::Response {
    solidcraft_ui_kit::text(ui, value, Text::Cell)
}

/// What goes into the spindle here, in change order, with the shop's time
/// law behind the estimate (M3.2 stage C). #5960: the SolidCraft kit's
/// table, which scrolls sideways in a narrow pane.
fn readout(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let u = state.units();
    let rows = camcraft_app::tool_list::for_setup(&state.world, ctx);
    if rows.is_empty() {
        ui.label("Tool list: no generated operation in this setup yet.");
        return;
    }
    ui.label(
        // #6108: the note names the per-load allowance the tool row adds.
        RichText::new(format!("In change order. Cut and rapid are path lengths. A tool change adds {TOOL_CHANGE_S:.0} s."))
            .small()
            .weak(),
    );
    let mins = camcraft_app::setup_sheet::minutes;
    // (row key, cells): each tool, then its operations (#6108), then its
    // tool-change allowance, so the lines under a tool add up to it.
    let mut cells: Vec<(String, [String; 8])> = Vec::new();
    for row in &rows {
        let c = [
            row.tool.clone(),
            row.ops.len().to_string(),
            row.changes.to_string(),
            units::len(row.cut_mm, u, 2),
            units::len(row.rapid_mm, u, 2),
            mins(row.cut_min),
            mins(row.rapid_min),
            mins(row.minutes),
        ];
        cells.push((format!("{} {}", c[0], c[7]), c));
        for op in &row.ops {
            let c = op_cells(state, op);
            cells.push((format!("{op} {}", c[7]), c));
        }
        let change = mins(row.changes as f64 * TOOL_CHANGE_S / 60.0);
        let c = ["  tool change(s)".to_owned(), String::new(), row.changes.to_string(), String::new(), String::new(), String::new(), String::new(), change];
        cells.push((format!("{} tool change(s) {}", row.tool, c[7]), c));
    }
    let columns: Vec<Column<'_>> = READOUT_HEADS
        .iter()
        .enumerate()
        .map(|(i, head)| {
            if i == 0 {
                Column::new(head, 2.0).flex().min_content_width(120.0)
            } else {
                fixed(ui, head, &cells.iter().filter_map(|(_, c)| c.get(i).cloned()).collect::<Vec<_>>())
            }
        })
        .collect();
    table_custom(ui, "tool_list_readout", &columns, "", |ui, table| {
        table.headers(ui, |_, _| false);
        for (key, c) in &cells {
            // The row reads as the tool (or the operation) and its time;
            // the tools table's row is the tool's name.
            let row = table.row(ui, key, false, |row| {
                for value in c {
                    row.cell(|ui| text(ui, value));
                }
            });
            if row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
    ui.label(format!(
        "Setup total: est {} min",
        camcraft_app::setup_sheet::minutes(camcraft_app::tool_list::setup_minutes(
            &state.world,
            ctx
        )),
    ));
}

/// One operation's line under its tool (#6108): its travel and minutes
/// when current; "stale" for a cached path that is not current, "-" with
/// no path at all - never a 0 for a time that is not known.
fn op_cells(state: &State, op: &str) -> [String; 8] {
    let w = &state.world;
    let e = model::find_by_name(w, op);
    let name = format!("  {op}");
    match e.as_ref().and_then(|e| op_time::estimate(w, e)) {
        Some(t) => {
            let mins = camcraft_app::setup_sheet::minutes;
            let u = state.units();
            [name, String::new(), String::new(), units::len(t.cut_mm, u, 2), units::len(t.rapid_mm, u, 2), mins(t.cut_s / 60.0), mins(t.rapid_s / 60.0), mins(t.secs() / 60.0)]
        }
        None => {
            let word = if e.is_some_and(|e| op_time::cached(w, &e).is_some()) { "stale" } else { "-" };
            let dash = || "-".to_owned();
            [name, String::new(), String::new(), dash(), dash(), dash(), dash(), word.to_owned()]
        }
    }
}

/// The tools this setup's operations use, in program order: number,
/// size, kind, how many operations - and the editor one click away.
/// Tools live in the document's library (decision #343 (b)), so the note
/// says plainly that an edit reaches every setup using the tool.
/// #5960: the SolidCraft kit's table; Edit (and Enter on a row) opens
/// the tool in Properties, as before.
fn tool_table(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let used = tools_of(state, ctx);
    if used.is_empty() {
        ui.label("No operation in this setup uses a tool yet.");
        return;
    }
    ui.label(RichText::new("Tools live in the document's tool library: editing one here edits it in every setup that uses it.").small().weak());
    let rows: Vec<[String; 4]> = used
        .iter()
        .map(|(tool, ops)| {
            let number = tool_numbers::number_of(&state.world, tool).map_or_else(|| "?".to_owned(), |n| n.to_string());
            let size = model::find_by_name(&state.world, tool)
                .and_then(|e| model::tool_of(&state.world, &e))
                .map_or_else(|| "missing".to_owned(), |t| format!("Ø{} {}", t.diameter, kind_name(t.kind)));
            [number, tool.clone(), size, ops.to_string()]
        })
        .collect();
    let numbers: Vec<String> = rows.iter().map(|r| r[0].clone()).collect();
    let counts: Vec<String> = rows.iter().map(|r| r[3].clone()).collect();
    let columns = [
        fixed(ui, TOOL_HEADS[0], &numbers),
        Column::new(TOOL_HEADS[1], 2.0).flex().min_content_width(120.0),
        Column::new(TOOL_HEADS[2], 1.0).flex().min_content_width(80.0),
        fixed(ui, TOOL_HEADS[3], &counts),
        Column::new(TOOL_HEADS[4], 0.0).icon_only().min_content_width(button_width(ui, EDIT)),
    ];
    let mut open: Option<String> = None;
    table_custom(ui, "setup_tool_table", &columns, "", |ui, table| {
        table.headers(ui, |_, _| false);
        for [number, tool, size, ops] in &rows {
            let mut reveal = false;
            let row = table.row(ui, tool, false, |row| {
                row.cell(|ui| text(ui, number));
                row.cell(|ui| {
                    super::tool_icons::named_glyph(ui, &state.world, tool);
                    text(ui, tool);
                });
                row.cell(|ui| text(ui, size));
                row.cell(|ui| text(ui, ops));
                row.cell(|ui| {
                    if revealed(ui, &mut reveal, |ui| solidcraft_ui_kit::button(ui, EDIT, Button::Small)).clicked() {
                        open = Some(tool.clone());
                    }
                });
            });
            if row.clicked() {
                open = Some(tool.clone());
            }
            if reveal || row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
    let names: Vec<String> = used.iter().map(|(t, _)| t.clone()).collect();
    if let Some(why) = tool_numbers::clash(&state.world, &names) {
        let ink = super::colorvision::text_inks(ui, &state.session_prefs).error;
        super::error_text::error_text(ui, ink, &why);
    }
    if let Some(tool) = open {
        crate::actions::target(state, crate::state::UiTarget::Tool(tool));
    }
}

/// (tool, operation count) for the setup's active operations, in program
/// order - the same walk as [`readout`] (#8885).
fn tools_of(state: &State, ctx: Option<&str>) -> Vec<(String, usize)> {
    camcraft_app::tool_list::for_setup(&state.world, ctx)
        .into_iter()
        .map(|row| (row.tool, row.ops.len()))
        .collect()
}
