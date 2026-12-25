//! The application bar's own pieces (#5232): the quick actions Save, Undo
//! and Redo in the slots that the kit leaves for them, plus the document
//! tabs. Split from `app_bar.rs` (the 400-line law).
//!
//! The quick actions draw CamCraft's glyphs from `assets/ui/` (the
//! ribbon's Save, Undo and Redo PNGs) and run the ribbon's command path.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{pos2, Button, Color32, CornerRadius, FontId, Image, Pos2, Rect, RichText, Sense, Ui, Vec2};
use solidcraft_ui_kit::Menu as KitMenu;

use crate::egui_app::icons::{Icon, IconSet};
use crate::egui_app::theme::{self, Tokens};
use crate::state::{DocumentId, DocumentSummary, State};

use super::cmd::{Cmd, tip_of};
use super::gates::{disabled_reason, enabled};
use super::run::run_direct;

/// One quick action: its command, its AccessKit name, its glyph and its text when the glyph is not loaded.
pub(in crate::egui_app) struct Quick {
    pub(in crate::egui_app) cmd: Cmd,
    pub(in crate::egui_app) name: &'static str,
    icon: Icon,
    short: &'static str,
}

/// The bar's quick actions, in bar order. The names differ from the
/// ribbon cells ("Save", "Undo", "Redo"), so that each name finds one
/// button.
pub(in crate::egui_app) static QUICK: [Quick; 3] = [
    Quick { cmd: Cmd::Save, name: "Quick Save", icon: Icon::Save, short: "S" },
    Quick { cmd: Cmd::Undo, name: "Quick Undo", icon: Icon::Undo, short: "U" },
    Quick { cmd: Cmd::Redo, name: "Quick Redo", icon: Icon::Redo, short: "R" },
];

/// The document tab's widest box; a longer name is cut.
const TAB_MAX: f32 = 220.0;
const TAB_MIN: f32 = 80.0;
const TAB_GAP: f32 = 4.0;
const PLUS_WIDTH: f32 = 26.0;

/// Draw each quick action at the centre that the kit gave it. A click runs
/// `run_direct`, the path of the ribbon cell and the menu row.
pub(super) fn quick_actions(ui: &mut Ui, state: &mut State, bar: Rect, slots: &[(usize, f32)], icons: Option<&IconSet>, ink: Color32) {
    for &(i, x) in slots {
        let Some(q) = QUICK.get(i) else { continue };
        let rect = Rect::from_center_size(
            Pos2::new(x, bar.center().y),
            Vec2::new(solidcraft_ui_kit::app_bar::ITEM_HEIGHT, super::menu_bar::bar_item_h(bar.height())),
        );
        let live = enabled(q.cmd, state);
        let hover = match disabled_reason(q.cmd, state) {
            Some(why) => why.to_owned(),
            None => tip_of(q.cmd, state).split('\t').next().unwrap_or_default().to_owned(),
        };
        let button = match icons.and_then(|s| s.texture(q.icon)) {
            Some(t) => Button::image(Image::new(t).fit_to_exact_size(Vec2::splat(16.0)).tint(ink)).frame(false),
            None => Button::new(RichText::new(q.short).color(ink)).frame(false),
        };
        // A child at the slot: the button allocates nothing in the bar's
        // own ui, so the panel keeps its exact height.
        let mut slot = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        if !live {
            slot.disable();
        }
        let resp = slot.put(rect, button).on_hover_text(&hover).on_disabled_hover_text(&hover);
        ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(q.name));
        if resp.clicked() {
            run_direct(q.cmd, state);
        }
    }
}

/// The document's name as its tab shows it: the project file's name, or
/// "Untitled", with a trailing `•` while it has unsaved changes.
#[cfg(test)]
pub(in crate::egui_app) fn document_name(state: &State) -> String {
    let file = state
        .project_path
        .as_ref()
        .and_then(|p| p.file_name())
        .map_or_else(|| "Untitled".to_owned(), |n| n.to_string_lossy().into_owned());
    if state.history.is_dirty() {
        format!("{file} •")
    } else {
        file
    }
}

/// The tab's close ×: its AccessKit name and its hover text.
pub(in crate::egui_app) const CLOSE_TAB: &str = "Close document";
pub(in crate::egui_app) const NEW_TAB: &str = "Start page and new document";
pub(in crate::egui_app) const MORE_TABS: &str = "More open documents";
/// The × box, in points.
const CLOSE_BOX: f32 = 18.0;

/// The tab's fill: the theme's active-tab ink with the bar's hover wash
/// over it, so that the chip stands out of the bar in both themes (the
/// tab ink alone is within a few levels of the bar's ground).
#[must_use]
pub(in crate::egui_app) fn tab_fill(skin: &theme::AppBar) -> Color32 {
    let (top, bottom) = (skin.hover.to_array(), skin.open.to_array());
    let keep = 255 - u16::from(top[3]);
    let mix = |t: u8, b: u8| (u16::from(t) + u16::from(b) * keep / 255).min(255) as u8;
    Color32::from_rgb(mix(top[0], bottom[0]), mix(top[1], bottom[1]), mix(top[2], bottom[2]))
}

/// A one point vertical line at `at`, between the menus and the quick actions.
pub(super) fn divider(ui: &Ui, at: Pos2, ink: Color32) {
    let half = 8.0;
    ui.painter().line_segment([Pos2::new(at.x, at.y - half), Pos2::new(at.x, at.y + half)], egui::Stroke::new(1.0, ink.gamma_multiply(0.3)));
}

/// The × of a tab closes that document through the lifecycle guard.
pub(in crate::egui_app) fn close_document(state: &mut State, id: DocumentId) {
    crate::actions::close_document(state, id);
}

fn tab_label(document: &DocumentSummary) -> String {
    let mut label = document.name.clone();
    if document.read_only {
        label.push_str(" [read only]");
    }
    if document.dirty {
        label.push_str(" •");
    }
    label
}

fn tab_plan(widths: &[f32], active: usize, available: f32) -> (Vec<usize>, Vec<usize>) {
    let with_gaps = |count: usize| count.saturating_sub(1) as f32 * TAB_GAP;
    let all: f32 = widths.iter().sum::<f32>() + with_gaps(widths.len());
    if all <= available {
        return ((0..widths.len()).collect(), Vec::new());
    }
    let Some(&active_width) = widths.get(active) else {
        return (Vec::new(), (0..widths.len()).collect());
    };
    // The active document always keeps its tab (#8630): it is planned
    // first, and when even its box does not fit the room the strip draws
    // it shortened. A neighbour with a shorter name never takes its
    // place in the strip.
    let mut shown = vec![active];
    let mut used = active_width.min(available);
    for distance in 1..widths.len() {
        let before = active.checked_sub(distance).filter(|index| *index < widths.len());
        let after = active
            .checked_add(distance)
            .filter(|index| *index < widths.len());
        for index in [after, before].into_iter().flatten() {
            if shown.contains(&index) {
                continue;
            }
            let needed = widths[index] + TAB_GAP;
            if used + needed > available {
                continue;
            }
            shown.push(index);
            used += needed;
        }
    }
    shown.sort_unstable();
    let hidden = (0..widths.len()).filter(|index| !shown.contains(index)).collect();
    (shown, hidden)
}

fn overflow_tabs(
    ui: &mut Ui,
    state: &mut State,
    documents: &[DocumentSummary],
    hidden: &[usize],
    rect: Rect,
    skin: &theme::AppBar,
) {
    let response = ui.interact(rect, ui.scope_id().with("camcraft-document-tab-more"), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, MORE_TABS)
    });
    if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), skin.hover);
    }
    let glyph = Rect::from_center_size(
        rect.center(),
        Vec2::splat(solidcraft_ui_kit::app_bar::ITEM_ICON_SIZE),
    );
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "chevron", skin.text);
    if !response.clicked() && !KitMenu::response_is_open(&response) {
        return;
    }
    let items: Vec<_> = hidden
        .iter()
        .filter_map(|index| documents.get(*index).map(|document| (*index, document)))
        .map(|(index, document)| {
            solidcraft_ui_kit::Item::action(
                &index.to_string(),
                &tab_label(document),
                "",
            )
        })
        .collect();
    let out = KitMenu::button_items_output(&response, &items);
    if let Some(picked) = out.picked
        && let Ok(index) = picked.id.parse::<usize>()
        && let Some(document) = documents.get(index)
    {
        crate::actions::activate_document(state, document.id);
    }
}

/// All open documents and their × controls, plus the `+` that opens Home.
pub(super) fn doc_tab(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let skin = theme::app_bar(pal);
    let bar = ui.max_rect();
    let documents = state.document_summaries();
    let font = FontId::proportional(pal.font_label);
    let widths: Vec<_> = documents
        .iter()
        .map(|document| {
            let text = ui
                .painter()
                .layout_no_wrap(tab_label(document), font.clone(), skin.text)
                .size()
                .x;
            (text + 12.0 + 8.0 + CLOSE_BOX + 6.0)
                .clamp(TAB_MIN, TAB_MAX)
                .min((bar.width() - PLUS_WIDTH).max(TAB_MIN))
        })
        .collect();
    let active = documents
        .iter()
        .position(|document| document.active)
        .unwrap_or(0);
    let all = widths.iter().sum::<f32>()
        + widths.len().saturating_sub(1) as f32 * TAB_GAP;
    let needs_overflow = all > (bar.width() - PLUS_WIDTH).max(0.0);
    let overflow_width = if needs_overflow { PLUS_WIDTH } else { 0.0 };
    let tab_room = (bar.width() - PLUS_WIDTH - overflow_width).max(0.0);
    let (shown, hidden) = tab_plan(&widths, active, tab_room);
    let mut left = bar.left();
    let shown_count = shown.len();
    for (position, index) in shown.into_iter().enumerate() {
        let Some(document) = documents.get(index) else {
            continue;
        };
        let width = if shown_count == 1 {
            widths[index].min(tab_room)
        } else {
            widths[index]
        };
        let rect = Rect::from_min_size(
            pos2(left, bar.top()),
            Vec2::new(width, bar.height()),
        );
        left += width;
        if position + 1 < shown_count {
            left += TAB_GAP;
        }
        let cross = Rect::from_center_size(
            Pos2::new(rect.right() - 6.0 - CLOSE_BOX / 2.0, rect.center().y),
            Vec2::splat(CLOSE_BOX),
        );
        let body = rect;
        let response = ui.interact(
            body,
            ui.scope_id().with(("camcraft-document-tab", document.id.value())),
            Sense::click(),
        );
        let name = tab_label(document);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::accesskit::Role::Tab,
                document.active,
                true,
                &name,
            )
        });
        let fill = if document.active {
            tab_fill(&skin)
        } else if response.hovered() {
            skin.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
        if width >= 12.0 + 6.0 + CLOSE_BOX + 4.0 {
            let text = Rect::from_min_max(
                rect.min + Vec2::new(12.0, 0.0),
                pos2(cross.left() - 4.0, body.bottom()),
            );
            let galley = ui.painter().layout_no_wrap(name, font.clone(), skin.text);
            let at = Pos2::new(text.left(), rect.center().y - galley.size().y / 2.0);
            ui.painter()
                .with_clip_rect(text.intersect(ui.clip_rect()))
                .galley(at, galley, skin.text);
        }
        let path = document.path.as_ref().map_or_else(
            || "Not saved yet".to_owned(),
            |path| path.display().to_string(),
        );
        let response = response.on_hover_text(path);
        let close = ui.interact(
            cross,
            ui.scope_id().with(("camcraft-document-close", document.id.value())),
            Sense::click(),
        );
        if response.middle_clicked() {
            close_document(state, document.id);
        } else if response.clicked() && !close.clicked() {
            crate::actions::activate_document(state, document.id);
        }
        close.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Button,
                true,
                CLOSE_TAB,
            )
        });
        if close.hovered() {
            ui.painter().rect_filled(cross, CornerRadius::same(4), skin.hover);
        }
        let glyph = Rect::from_center_size(cross.center(), Vec2::splat(12.0));
        solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "close", skin.text);
        if close.on_hover_text(CLOSE_TAB).clicked() {
            close_document(state, document.id);
        }
    }
    if needs_overflow {
        let rect = Rect::from_min_size(
            pos2(left, bar.top()),
            Vec2::new(overflow_width, bar.height()),
        );
        overflow_tabs(ui, state, &documents, &hidden, rect, &skin);
        left += overflow_width;
    }
    let plus = Rect::from_min_size(
        pos2(left, bar.top()),
        Vec2::new(PLUS_WIDTH, bar.height()),
    );
    let response = ui.interact(
        plus,
        ui.scope_id().with("camcraft-document-tab-new"),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, NEW_TAB)
    });
    if response.hovered() {
        ui.painter().rect_filled(plus, CornerRadius::same(4), skin.hover);
    }
    let glyph = Rect::from_center_size(plus.center(), Vec2::splat(14.0));
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "plus", skin.text);
    if response
        .on_hover_text("Open the Start page to create or open a document")
        .clicked()
    {
        crate::egui_app::home::open(state);
    }
}
