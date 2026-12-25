//! The rows of View > Panels: the panel toggles, the Panel setups row and
//! Reset layout. A row only files a `LayoutRequest`; the workspace seam (`egui_app::workspace`, #5228)
//! carries it out. The viewport is permanent; the browser and the
//! properties pane may close, and a row reopens them at their default
//! side or rebuilds the whole default layout. Layout is view state -
//! immediate-mode, never a command, never written to the project file.
//! Provenance: our own code; no HSMWorks material involved.
//! The property-page form helpers (`prop_row`, `group`, `auto_value`,
//! `status_banner`, `action_bar`, ...) live in `form` and are re-exported
//! here: one layout module for the dock and the pages alike. The Auto row
//! over the app's seed law (`auto_opt`, #6888) lives in `auto_row` and is
//! re-exported the same way, so the pages' call path did not change.

mod controls;
pub(crate) mod guide;
mod row_name;
mod form;
// #6888: the Auto row over the app's one seed law (split from `form`).
mod auto_row;
mod kit_row;
// #5962 slice 2: the seam's fields fill a kit row's control column.
mod kit_fill;
mod scroll_gutter;
mod searchable_combo;
// #6302: the choice control (kit segments or dropdown).
mod segments;
mod solidcraft;
// #655: the two icons that the kit paints inside its controls.
mod kit_icons;
// #5953: the words that the kit reads by id.
mod kit_text;
// #2516: Tab, Shift+Tab and Enter over the pane's value fields.
pub mod field_ring;
// #6443: the command search's find-a-field request.
pub(crate) mod field_find;
// #1122: the page status banner and the action bar (split from `form`).
mod status;
pub(crate) use controls::*;
pub(crate) use form::*;
pub(crate) use auto_row::*;
pub(crate) use status::*;
pub(crate) use row_name::*;
pub(crate) use kit_fill::field_width;
#[cfg(test)]
pub(crate) use kit_fill::book_len as fill_book_len;
pub(crate) use segments::{Look, Seg, choice_line, choice_primary, kit_segments};
pub(crate) mod shelf_popup;
pub(crate) use searchable_combo::{SearchItem, searchable_combo};
pub(crate) use kit_icons::ensure_installed as ensure_kit_icons;
#[cfg(test)]
pub(crate) use kit_text::KIT_CLOSE;
pub(crate) use scroll_gutter::{band_reserve, keep_scroll_gutter, note_band, pane_cut};
pub(crate) use solidcraft::{
    kit_button, kit_checkbox, kit_choice, kit_danger, kit_dropdown, kit_frame_start, kit_menu,
    kit_menu_compact, kit_number_field_preserving, kit_primary, solidcraft_check_row,
};
#[cfg(test)]
pub(crate) mod auto_probe;
#[cfg(test)]
mod auto_opt_tests;
#[cfg(test)]
mod banner_tests;
#[cfg(test)]
mod segments_tests;
#[cfg(test)]
mod form_seam_families;
#[cfg(test)]
mod form_seam_tests;
#[cfg(test)]
mod form_seam_ops_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod kit_section_tests;

use crate::state::Panel;

// -------------------------------------------------------- View > Panels

/// One row of View > Panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewRow {
    /// Listed, always checked, inert: the viewport cannot close.
    Viewport,
    Panel(Panel),
    /// #2339: open the Panel setups window (save, load, delete).
    Setups,
    Reset,
}

pub(crate) const ROWS: [ViewRow; 7] = [
    ViewRow::Viewport,
    ViewRow::Panel(Panel::Browser),
    ViewRow::Panel(Panel::Properties),
    ViewRow::Panel(Panel::AiChat),
    ViewRow::Panel(Panel::OperationGraph),
    ViewRow::Setups,
    ViewRow::Reset,
];

pub(crate) fn row_label(r: ViewRow) -> &'static str {
    match r {
        ViewRow::Viewport => "Viewport",
        ViewRow::Panel(Panel::Browser) => "Browser",
        ViewRow::Panel(Panel::Properties) => "Properties",
        ViewRow::Panel(Panel::AiChat) => "AI Chat",
        ViewRow::Panel(Panel::OperationGraph) => super::operation_graph::ROW,
        ViewRow::Setups => "Panel setups...",
        ViewRow::Reset => "Reset layout",
    }
}

/// #7534: whether `row` is listed. The Operation graph row is listed only
/// while the "DEBUG Operation graph" setting is on; each other row always.
pub(crate) fn listed(row: ViewRow, debug_op_graph: bool) -> bool {
    debug_op_graph || row != ViewRow::Panel(Panel::OperationGraph)
}
