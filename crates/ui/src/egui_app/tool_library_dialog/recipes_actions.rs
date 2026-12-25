//! #4337 (U11 of #3663): the Recipes tab's button row under the table -
//! "Add material…", "Suggest feeds and speeds" and "Copy recipes from
//! tool…". Each one writes the window's draft only; the editor's one
//! Apply lands it as `ChangeTool`, one undo step. A button that cannot act
//! is disabled and says why on hover. The three menus are SolidCraft's kit
//! menu (#5959).
//! Provenance: our own controls over `recipes_fill`; no HSMWorks
//! material involved.

use crate::egui_app::layout::{button, shelf_popup};
use egui::Ui;
use solidcraft_ui_kit::{Item, Menu};

use camcraft_app::model;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;

use super::recipes_fill::{add_material, addable, copy_rows, copyable, suggest, suggest_refusal};
use crate::state::State;

/// The menu button that adds a row for a material.
pub(crate) const ADD: &str = "Add material…";
/// The menu button that fills a material's row from the cutting table.
pub(crate) const SUGGEST: &str = "Suggest feeds and speeds";
/// The menu button that copies the rows of another tool.
pub(crate) const COPY: &str = "Copy recipes from tool…";

/// The three buttons. `stock` is the stock material in force: Suggest
/// offers it first.
pub(super) fn buttons(ui: &mut Ui, state: &mut State, stock: Option<WorkMaterial>) {
    ui.horizontal_wrapped(|ui| {
        // #4456: a button's text never wraps to a second line.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        add_button(ui, state);
        suggest_button(ui, state, stock);
        copy_button(ui, state);
    });
}

fn add_button(ui: &mut Ui, state: &mut State) {
    let offers: Vec<WorkMaterial> = addable(&state.tool_ui.cutting).collect();
    let r = trigger(
        ui,
        ADD,
        !offers.is_empty(),
        "a row for one more work material, from the tool's own rpm and feed",
        "each work material has its row",
    );
    let items = || offers.iter().enumerate().map(|(k, m)| Item::action(&k.to_string(), m.label(), "")).collect::<Vec<_>>();
    if let Some(m) = picked(&r, items).and_then(|k| offers.get(k))
        && add_material(&mut state.tool_ui, *m)
    {
        *state.status = format!("{} row added - Apply writes it to the tool", m.label());
    }
}

/// A menu button of the row: greyed with `off` on hover while it cannot act.
fn trigger(ui: &mut Ui, label: &str, live: bool, tip: &str, off: &str) -> egui::Response {
    ui.add_enabled_ui(live, |ui| button(ui, label).on_hover_text(tip).on_disabled_hover_text(off)).inner
}

/// The menu of `r` on SolidCraft's kit menu (#5959): the index of the
/// picked row. The rows are built only while the menu is open.
fn picked(r: &egui::Response, items: impl FnOnce() -> Vec<Item>) -> Option<usize> {
    if !r.clicked() && !Menu::response_is_open(r) {
        return None;
    }
    shelf_popup::button_items(r, &items()).and_then(|item| item.id.parse().ok())
}

/// The materials Suggest offers: the stock material first, then each one
/// that a plain row of the draft names.
#[must_use]
pub(crate) fn suggest_offers(rows: &[CuttingRow], stock: Option<WorkMaterial>) -> Vec<WorkMaterial> {
    let named = rows.iter().filter(|r| !r.is_recipe()).filter_map(|r| r.material);
    let mut v: Vec<WorkMaterial> = stock.into_iter().chain(named).collect();
    let mut seen = Vec::with_capacity(v.len());
    v.retain(|m| {
        let new = !seen.contains(m);
        seen.push(*m);
        new
    });
    v
}

/// "Suggest feeds and speeds": a menu of the materials; the pick fills
/// that material's row from the cutting table.
fn suggest_button(ui: &mut Ui, state: &mut State, stock: Option<WorkMaterial>) {
    let offers = suggest_offers(&state.tool_ui.cutting, stock);
    let why = suggest_refusal(&state.tool_ui).or_else(|| {
        offers.is_empty().then(|| "add a material row, or state the stock material, first".to_owned())
    });
    let r = trigger(
        ui,
        SUGGEST,
        why.is_none(),
        "fill a material's row with the cutting table's spindle rpm and feed for this tool",
        why.as_deref().unwrap_or_default(),
    );
    let items = || {
        offers
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let text = if Some(*m) == stock { format!("{} {}", super::recipes_tab::STAR, m.label()) } else { m.label().to_owned() };
                Item::action(&k.to_string(), &text, "")
            })
            .collect()
    };
    let pick = picked(&r, items).and_then(|k| offers.get(k).copied());
    let Some(m) = pick else {
        return;
    };
    // #6889: the same judged machine the MCP suggestion reads - the
    // mounted machine, or the default machine file with none mounted.
    let (machine, _default) = camcraft_app::cutting_limits::judged_machine(&state.world, None);
    *state.status = match suggest(&mut state.tool_ui, m, machine.as_ref()) {
        Ok(()) => format!("{} row suggested (rpm and feed set) - Apply writes it to the tool", m.label()),
        Err(why) => format!("No suggestion: {why}"),
    };
}

/// "Copy recipes from tool…": a menu of the other document tools. The
/// rows of a tool are read only while the menu is open.
fn copy_button(ui: &mut Ui, state: &mut State) {
    let me = state.tool_ui.name.clone();
    let others: Vec<String> = state.tool_names().into_iter().filter(|n| *n != me).collect();
    let r = trigger(ui, COPY, !others.is_empty(), "copy another tool's material rows into this draft", "no other tool is in the document");
    if !r.clicked() && !Menu::response_is_open(&r) {
        return;
    }
    let rows: Vec<Vec<CuttingRow>> = others
        .iter()
        .map(|n| {
            model::find_by_name(&state.world, n)
                .and_then(|e| model::tool_of(&state.world, &e))
                .map(|t| copyable(&t.cutting).copied().collect())
                .unwrap_or_default()
        })
        .collect();
    let items: Vec<Item> = others
        .iter()
        .zip(&rows)
        .enumerate()
        .map(|(k, (n, rows))| Item::action(&k.to_string(), n, "").off_because(rows.is_empty().then(|| format!("tool {n} has no material rows"))))
        .collect();
    let pick = shelf_popup::button_items(&r, &items).and_then(|item| item.id.parse::<usize>().ok());
    if let Some((n, rows)) = pick.and_then(|k| others.get(k).zip(rows.get(k))) {
        let count = copy_rows(&mut state.tool_ui, rows);
        *state.status = format!("{count} rows copied from tool {n} - Apply writes them to the tool");
    }
}
