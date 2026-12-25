//! #3892 (U1 of #3663): the tools list of the tool library window. Moved
//! here from the retired dock tab (#2002, #2029).
//! #3897 (U6): the tool categories stand on the left of the rows
//! (`categories`), and each Document row starts with a small drawing of
//! the tool (`thumbs`, cached) and has a Gauge column: the holder's gauge
//! length plus the stick-out, for a tool in a library holder. #7024: the
//! Holder and Gauge texts and their hovers are in `list_holder`.
//! #3898 (U7): a third source, "My library", shows the component library
//! (`components`).
//! #4335 (U9): one header row (`list_header`) with the source tabs, the
//! one search box and the file buttons. The search matches the name, the
//! type, the diameters, the holder, the tool number, the part number and
//! the vendor (`search`); State keeps the rows and the hits
//! (`state_tool_list`), so a still frame builds nothing. "N of M tools"
//! heads the rows; the rail lists every category with its count. Document
//! and Catalog rows have the same columns, with the Recipes count and, on
//! a Catalog row, the "in document" mark. A click on a Document row's name
//! opens the tool in the editor.
//! #5960: the rows are the SolidCraft kit's table (`table_custom`, its
//! heads, rows and cells); a head sorts the rows (`list_sort`).
//! Provenance: our own catalog and library controls in the SolidCraft
//! kit's table; no HSMWorks material involved.

use super::super::browser_tree::kind_name;
use super::super::tool_icons;
use crate::state::{CommandKind, State, ToolRow, ToolSource};
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};
use camcraft_app::model;
use egui::Ui;
use solidcraft_ui_kit::{Button, Column, Text, TableRow, table_custom};
use super::super::kit_table::revealed;

#[path = "list_sort.rs"]
mod sort;
#[path = "list_holder.rs"]
pub(crate) mod holder;

/// The text when no row matches the search and the category.
pub(crate) const NO_MATCH: &str = "No tools match the filters.";
/// The Recipes column's head.
pub(crate) const RECIPES: &str = "Recipes";
/// The mark of a Catalog row whose name the document has.
pub(crate) const IN_DOCUMENT: &str = "in document";
/// The button of a Catalog row that the document does not have.
pub(crate) const ADD: &str = "Add";
/// The width of the category column.
const CATEGORY_W: f32 = 140.0;
/// The least width of a name, type or holder column when the width is short.
const FLEX_FLOOR: f32 = 44.0;
/// The kit table's id (its handles are `dialog:table:{id}:{tool name}`).
const TABLE: &str = "tool_library_rows";
/// The names of the two columns without a visible head.
const DRAWING: &str = "Drawing";
const MARK: &str = "Mark";
/// The tooltip of a Document row's name.
const EDIT_HINT: &str = "edit this tool in this window";

/// The Gauge column's head in the document's unit.
#[must_use]
pub(crate) fn gauge_head(u: Unit) -> String {
    format!("Gauge {}", u.suffix())
}

/// The column heads in the document's unit (#3663 section 1): the
/// drawing, T, Name, Type, Ø, Flute, Flutes, Holder, Gauge, Recipes and
/// the mark.
#[must_use]
pub(crate) fn heads(u: Unit) -> [String; 11] {
    let s = u.suffix();
    [
        String::new(),
        "T".into(),
        "Name".into(),
        "Type".into(),
        format!("Ø {s}"),
        format!("Flute {s}"),
        "Flutes".into(),
        "Holder".into(),
        gauge_head(u),
        RECIPES.into(),
        String::new(),
    ]
}

/// "N of M tools".
#[must_use]
pub(crate) fn count_text(shown: usize, total: usize) -> String {
    format!("{shown} of {total} tools")
}

/// A length in the document's unit, without the zeros at the end.
#[must_use]
pub(crate) fn compact(v_mm: f64, u: Unit) -> String {
    let prec = if u == Unit::Inches { 4 } else { 3 };
    let s = format!("{:.prec$}", units::to_display(v_mm, u));
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".to_owned() } else { s.to_owned() }
}

pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    super::list_header::draw(ui, state);
    ui.separator();
    let Some(source) = state.tool_library.as_ref().map(|v| v.source) else {
        return;
    };
    if source == ToolSource::Library {
        super::components::draw(ui, state);
        return;
    }
    let query = state.tool_search.clone();
    let hits = state.tool_hits(source, &query);
    let category = state.tool_library.as_ref().and_then(|v| v.category);
    ui.horizontal_top(|ui| {
        let pick = ui
            .vertical(|ui| {
                ui.set_width(CATEGORY_W);
                egui::ScrollArea::vertical()
                    .id_salt("tool_library_categories")
                    .auto_shrink([false, false])
                    .show(ui, |ui| super::categories::draw(ui, &hits.counts, hits.hits.len(), category))
                    .inner
            })
            .inner;
        if let Some(pick) = pick
            && let Some(view) = state.tool_library.as_mut()
        {
            view.category = pick;
        }
        ui.separator();
        ui.vertical(|ui| {
            let mut shown: Vec<&ToolRow> = hits
                .hits
                .iter()
                .filter_map(|i| hits.rows.get(*i))
                .filter(|r| super::categories::passes(category, &r.tool))
                .collect();
            sort::apply(&mut shown, sort::current(ui.ctx()));
            ui.weak(count_text(shown.len(), hits.rows.len()));
            egui::ScrollArea::vertical()
                .id_salt("tool_library_rows")
                .auto_shrink([false, false])
                .show(ui, |ui| rows(ui, state, source, &shown));
        });
    });
}

/// The document's tools, by name, in document order (the editor's rail).
pub(super) fn document_tools(state: &State) -> Vec<(String, Tool)> {
    state
        .tool_names()
        .into_iter()
        .filter_map(|name| {
            let tool = model::find_by_name(&state.world, &name).and_then(|e| model::tool_of(&state.world, &e))?;
            Some((name, tool))
        })
        .collect()
}

/// The kit table's columns (#5960): the drawing and the mark keep their
/// names for automation and show no head; the name, the type and the
/// holder share the width left by the number columns. #7023: when the
/// columns do not fit the width, the three sharing columns give up room
/// (not under [`FLEX_FLOOR`]) so the mark column, with Add, stays in view.
fn columns<'a>(ui: &Ui, heads: &'a [String; 11], source: ToolSource) -> Vec<Column<'a>> {
    let fixed = |i: usize, head: &str| match i {
        // A Catalog or library row draws no thumbnail: its drawing column
        // takes no room, which keeps the mark column in view (#7023).
        0 if source != ToolSource::Document => 0.0,
        0 => super::thumbs::CELL.x,
        10 => mark_width(ui),
        _ => head_width(ui, head),
    };
    let wanted = |i: usize| match i {
        2 => 120.0,
        3 => 70.0,
        _ => 60.0,
    };
    let flex_ix = [2_usize, 3, 7];
    let fixed_sum: f32 = heads.iter().enumerate().filter(|(i, _)| !flex_ix.contains(i)).map(|(i, h)| fixed(i, h)).sum();
    // The kit's gaps between the columns (8 pt each and 2 at the edges), and
    // room for the table's frame margins, the scroll bar and a spare.
    let t = solidcraft_theme::Tokens::get();
    let gaps = t.space_8 * (heads.len() + 1) as f32 + t.space_4 * 2.0;
    let room = ui.available_width() - fixed_sum - gaps - t.space_14 * 5.0;
    // A head keeps its whole text, so the floor is the head's own width.
    let floor = |i: usize| head_width(ui, heads.get(i).map_or("", String::as_str)).max(FLEX_FLOOR);
    let mins = flex_mins(room, flex_ix.map(floor), flex_ix.map(wanted));
    let mut slots = [0.0_f32; 11];
    for (i, m) in flex_ix.into_iter().zip(mins) {
        if let Some(slot) = slots.get_mut(i) {
            *slot = m;
        }
    }
    let flex_min = |i: usize| slots.get(i).copied().unwrap_or(0.0);
    heads
        .iter()
        .enumerate()
        .map(|(i, head)| match i {
            0 => Column::new(DRAWING, 0.0).icon_only().min_content_width(fixed(i, head)),
            2 => Column::new(head, 2.0).flex().min_content_width(flex_min(i)),
            3 => Column::new(head, 1.0).flex().min_content_width(flex_min(i)),
            7 => Column::new(head, 1.5).flex().min_content_width(flex_min(i)),
            10 => Column::new(MARK, 0.0).icon_only().min_content_width(fixed(i, head)),
            _ => Column::new(head, 0.0).min_content_width(fixed(i, head)),
        })
        .collect()
}

/// The minimum widths of the name, type and holder columns (#7023): each
/// is its floor (the head's own width) and never less, and the room above
/// the floors goes to the name first, then the type, then the holder, up to
/// the width each column wants. A floor above its wish stays the floor.
#[must_use]
pub(crate) fn flex_mins(room: f32, floors: [f32; 3], wanted: [f32; 3]) -> [f32; 3] {
    let mut extra = (room - floors.iter().sum::<f32>()).max(0.0);
    let mut out = floors;
    for (m, w) in out.iter_mut().zip(wanted) {
        let give = extra.min((w - *m).max(0.0));
        *m += give;
        extra -= give;
    }
    out
}

/// The room of the mark column: the "in document" text in the kit's cell
/// face (the Add button is narrower).
fn mark_width(ui: &Ui) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let font = egui::FontId::proportional(t.font_label);
    (ui.painter().layout_no_wrap(IN_DOCUMENT.to_owned(), font, t.form_ink).size().x + t.space_4).ceil()
}

/// The room a sorting head needs: its text in the kit's heading face and
/// the kit's sort chevron beside it, so the head is not cut.
fn head_width(ui: &Ui, head: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let font = solidcraft_ui_kit::type_face::semibold(t.font_small);
    let text = ui.painter().layout_no_wrap(head.to_owned(), font, t.form_dim).size().x;
    (text + t.space_14 + t.space_4 * 2.0).ceil()
}

/// One cell's text in the kit's cell style.
fn text(ui: &mut Ui, value: &str) -> egui::Response {
    solidcraft_ui_kit::text(ui, value, Text::Cell)
}

/// The rows. A Document row's name opens the tool in this window's editor
/// (#3893: view state; the Properties subject and the selection do not
/// change). A Catalog row ends with the "in document" mark or Add (the
/// `AddTool` command). No rows: the kit table says `NO_MATCH`.
fn rows(ui: &mut Ui, state: &mut State, source: ToolSource, rows: &[&ToolRow]) {
    let u = state.units();
    let heads = heads(u);
    let layout = columns(ui, &heads, source);
    let mut picked = Picked::default();
    // The kit table scrolls sideways; the list's area scrolls the rows.
    table_custom(ui, TABLE, &layout, NO_MATCH, |ui, table| {
        table.headers(ui, |ui, col| sort::header(ui, col, heads.get(col).map_or("", String::as_str)));
        for r in rows {
            let row = table.row(ui, &r.name, false, |row| cells(row, r, source, u, &mut picked));
            // The row itself takes the keyboard on Tab (it is the kit's
            // row button); a cell asks through `revealed`.
            if std::mem::take(&mut picked.reveal) || row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
    if let Some(name) = picked.edit {
        super::leave_prompt::open_tool(state, &name);
    }
    if let Some((name, tool)) = picked.add {
        state.pending.push_back(CommandKind::AddCatalogTool { name, tool });
    }
}

/// What a click in the rows asks for: open a tool, or add a catalog tool;
/// and whether the row is to scroll into view.
#[derive(Default)]
struct Picked {
    edit: Option<String>,
    add: Option<(String, Tool)>,
    reveal: bool,
}

fn cells(row: &mut TableRow<'_>, r: &ToolRow, source: ToolSource, u: Unit, picked: &mut Picked) {
    let t = &r.tool;
    row.cell(|ui| {
        if source == ToolSource::Document {
            super::thumbs::draw(ui, &r.name, t, r.holder.is_some());
        }
    });
    row.cell(|ui| text(ui, &r.number.map_or_else(|| "-".to_owned(), |n| n.to_string())));
    row.cell(|ui| {
        if source == ToolSource::Document {
            let name = revealed(ui, &mut picked.reveal, |ui| solidcraft_ui_kit::name_cell_with_hint(ui, &r.name, false, EDIT_HINT));
            if name.clicked() {
                picked.edit = Some(r.name.clone());
            }
        } else {
            // The kind's glyph and the name share one cell (#661).
            tool_icons::glyph(ui, tool_icons::catalog_row_icon(t));
            revealed(ui, &mut picked.reveal, |ui| text(ui, &r.name));
        }
    });
    row.cell(|ui| text(ui, kind_name(t.kind)));
    row.cell(|ui| text(ui, &compact(t.diameter, u)));
    row.cell(|ui| text(ui, &compact(t.flute_len, u)));
    row.cell(|ui| text(ui, &t.flutes.map_or_else(|| "-".to_owned(), |z| z.to_string())));
    // #7024: a catalog tool states no holder; a document tool says which
    // holder it has, or that it has none.
    let held = r.holder.as_ref();
    row.cell(|ui| match source {
        ToolSource::Document => {
            text(ui, &holder::cell(held, u)).on_hover_text(holder::cell_hint(held, t, u));
        }
        _ => {
            text(ui, "-");
        }
    });
    row.cell(|ui| match source {
        ToolSource::Document => {
            text(ui, &holder::gauge(held, u)).on_hover_text(holder::gauge_hint(held));
        }
        _ => {
            text(ui, "-").on_hover_text("a catalog tool states no holder");
        }
    });
    row.cell(|ui| text(ui, &t.cutting.len().to_string()).on_hover_text("the cutting data rows: one for each workpiece material"));
    row.cell(|ui| match source {
        ToolSource::Catalog if r.in_document => {
            text(ui, IN_DOCUMENT).on_hover_text("the document has a tool of this name");
        }
        ToolSource::Catalog => {
            let add = revealed(ui, &mut picked.reveal, |ui| solidcraft_ui_kit::button(ui, ADD, Button::Small))
                .on_hover_text("put this catalog tool into the document (one undo step)");
            if add.clicked() {
                picked.add = Some((r.name.clone(), t.clone()));
            }
        }
        _ => {}
    });
}
