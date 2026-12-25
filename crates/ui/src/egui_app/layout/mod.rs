//! The ribbon's View door and its dropdown: the panel toggles it asks
//! for, the Panel setups row and Reset layout. The door only files a
//! `LayoutRequest`; the workspace seam (`egui_app::workspace`, #5228)
//! carries it out. The viewport is permanent; the browser and the
//! properties pane may close, and the door reopens them at their default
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

use egui::{Rect, Sense, Ui, Vec2};

use crate::state::{LayoutRequest, Panel, State};

use super::theme::Tokens;

// ------------------------------------------------------------ View door

/// One row of the View door's dropdown.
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

/// The View dropdown rows sit under the button and fit within the strip.
/// `debug_op_graph` is the setting that lists the Operation graph row.
pub(super) fn view_rows(
    button: Rect,
    strip: Rect,
    row_h: f32,
    w: f32,
    gap: f32,
    debug_op_graph: bool,
) -> Vec<(ViewRow, Rect)> {
    let left = button.left().min(strip.right() - w).max(strip.left());
    ROWS.iter()
        .filter(|r| listed(**r, debug_op_graph))
        .enumerate()
        .map(|(k, r)| {
            (
                *r,
                Rect::from_min_size(
                    egui::Pos2::new(left, button.bottom() + gap + k as f32 * row_h),
                    Vec2::new(w, row_h),
                ),
            )
        })
        .collect()
}

/// The open View door's dropdown: a foreground Area of toggle rows
/// (box filled = panel open) and the Reset row. A press on a live row
/// files a `LayoutRequest` and closes the door; an outside press closes
/// it. Nothing here touches the command queue.
pub(super) fn view_drop(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    id: egui::Id,
    button: Rect,
    rows: &[(ViewRow, Rect)],
) {
    let Some(top) = rows.first().map(|(_, r)| r.min) else {
        state.ribbon_view_open = false;
        return;
    };
    let g = pal.dropdown();
    let w = rows.first().map_or(g.menu_width, |(_, r)| r.width());
    let panel = Rect::from_min_size(top, Vec2::new(w, rows.len() as f32 * pal.row_height));
    let open = state.panels_open;
    let mut chose: Option<ViewRow> = None;
    egui::Area::new(id)
        .fixed_pos(panel.min)
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            let p = ui.painter();
            p.rect_filled(panel, pal.radius_menu, pal.ink);
            p.rect_stroke(
                panel,
                pal.radius_menu,
                egui::Stroke::new(1.0, pal.border),
                egui::StrokeKind::Outside,
            );
            for (k, (row, r)) in rows.iter().enumerate() {
                let resp = ui.interact(*r, id.with(("view-row", k)), Sense::click());
                let live = *row != ViewRow::Viewport;
                if resp.hovered() && live {
                    p.rect_filled(*r, 0.0, pal.field_hover);
                }
                let checked = match row {
                    ViewRow::Viewport => Some(true),
                    ViewRow::Panel(pn) => Some(open.get(*pn)),
                    ViewRow::Setups | ViewRow::Reset => None,
                };
                super::painted::menu_item(&resp, row_label(*row), live, checked);
                if let Some(on) = checked {
                    let b = Rect::from_center_size(
                        r.left_center() + Vec2::new(g.box_center_x, 0.0),
                        Vec2::splat(g.box_px),
                    );
                    p.rect_stroke(
                        b,
                        2.0,
                        egui::Stroke::new(1.0, pal.text_dim),
                        egui::StrokeKind::Inside,
                    );
                    if on {
                        p.rect_filled(b.shrink(2.0), 1.0, pal.accent);
                    }
                }
                p.text(
                    r.left_center() + Vec2::new(g.icon_text_x, 0.0),
                    egui::Align2::LEFT_CENTER,
                    row_label(*row),
                    egui::FontId::proportional(pal.font_row),
                    if live { pal.text } else { pal.text_faint },
                );
                let clicked = resp.clicked();
                if *row == ViewRow::Viewport {
                    resp.on_hover_text("The 3D viewport is always open");
                }
                if clicked {
                    chose = Some(*row);
                }
            }
        });
    match chose {
        // The inert row swallows its press: the list stays open, a
        // click on "always open" is not a reason to dismiss the door.
        Some(ViewRow::Viewport) => {}
        Some(ViewRow::Panel(p)) => {
            state.layout_request = Some(LayoutRequest::Toggle(p));
            state.ribbon_view_open = false;
        }
        Some(ViewRow::Setups) => {
            state.panel_setups_open = true;
            state.ribbon_view_open = false;
        }
        Some(ViewRow::Reset) => {
            state.layout_request = Some(LayoutRequest::Reset);
            state.ribbon_view_open = false;
        }
        None => {
            let outside = ui.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    && i.pointer.interact_pos().is_none_or(|p| {
                        !button.expand(g.gap).contains(p) && !rows.iter().any(|(_, r)| r.contains(p))
                    })
            });
            if outside {
                state.ribbon_view_open = false;
            }
        }
    }
}
