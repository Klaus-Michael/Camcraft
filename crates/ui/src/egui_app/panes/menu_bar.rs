//! Geometry and command-table tests for the application bar. Only File
//! remains a top-level menu; the other command-table menus are still indexed
//! for search and tests.

use crate::egui_app::theme::Tokens;

#[cfg(test)]
use camcraft_app::machine::Kind;

#[cfg(test)]
use super::cmd::Cmd;
#[cfg(test)]
use super::table;

/// The native application bar height, in points.
const BAR_H: f32 = camcraft_ui_kit::window_chrome::HEIGHT;
/// The space between two menu titles, text to text (revD: about 28 points).
pub(in crate::egui_app) const MENU_GAP: f32 = 28.0;
/// The padding at each side of a menu title's text, in points.
pub(in crate::egui_app) const MENU_PAD: f32 = 6.0;
/// The height of the application bar that holds the menus (#5232): the
/// 34-point title bar. The kit's items (26 points) centre on it.
#[must_use]
pub fn menu_bar_h(_t: &Tokens) -> f32 {
    BAR_H
}

/// The height of an item that the app draws in the bar (a quick action,
/// the document tab): the kit's item height, cut to the bar.
#[must_use]
pub(super) fn bar_item_h(bar: f32) -> f32 {
    solidcraft_ui_kit::app_bar::ITEM_HEIGHT.min(bar)
}

/// Every command the menu bar lists for a machine: the section doors and
/// their kinds, then the table's menu rows. Pure, for the table tests.
#[cfg(test)]
pub(in crate::egui_app) fn menu_cmds(machine: Kind) -> Vec<Cmd> {
    let mut out = Vec::new();
    for (s, kinds) in super::menu_rows::sections(machine) {
        out.push(Cmd::More(s));
        out.extend(kinds.into_iter().map(Cmd::Create));
    }
    out.extend(table::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.cmd));
    out
}

/// Every command the ribbon shows for a machine and its pins: the cells,
/// the section doors and the kinds behind them.
#[cfg(test)]
pub(in crate::egui_app) fn ribbon_cmds(machine: Kind, pinned: &[usize]) -> Vec<Cmd> {
    let mut out = Vec::new();
    for g in super::cmd::ribbon_plan(machine, pinned) {
        if let Some(s) = g.section {
            out.push(Cmd::More(s));
        }
        out.extend(g.cells);
    }
    out
}
