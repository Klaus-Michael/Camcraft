//! The ribbon's drawn buttons and the View door's dropdown rows, split
//! from panes.rs (#4393; #5889: the kit row places the buttons); our own
//! design notes.

use egui::Rect;

use crate::egui_app::layout;
use crate::egui_app::theme::Tokens;

use super::cmd::Cmd;

/// The narrowest labelled button: the kit ribbon's own
/// (`solidcraft_ui_kit::ribbon::BUTTON_MIN_WIDTH`, #5500).
#[cfg(test)]
pub(in crate::egui_app) const BUTTON_MIN_W: f32 = solidcraft_ui_kit::ribbon::BUTTON_MIN_WIDTH;

/// One drawn ribbon button (#5889: placed by the kit row): which command
/// and where.
#[derive(Clone, Debug)]
pub(in crate::egui_app) struct Cell {
    pub cmd: Cmd,
    pub rect: Rect,
}

/// The View door's rows under `button` in `strip` - the one geometry the
/// draw and the tests share.
pub(in crate::egui_app) fn view_rows_of(
    button: Rect,
    strip: Rect,
    pal: &Tokens,
    debug_op_graph: bool,
) -> Vec<(layout::ViewRow, Rect)> {
    let g = pal.dropdown();
    let width = g.fit_width(g.menu_width, strip.width());
    layout::view_rows(button, strip, pal.row_height, width, g.gap, debug_op_graph)
}
