//! The ribbon's drawn buttons, split from panes.rs (#4393; #5889: the kit
//! row places the buttons); our own design notes.

use egui::Rect;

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
