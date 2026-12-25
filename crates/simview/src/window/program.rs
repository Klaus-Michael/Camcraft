//! The NC listing of the window (#2587): line number, the kind of the
//! worst finding in words, and the line. Only the visible rows are laid out.
//! Provenance: our own listing over egui's virtual scroll area.

use egui::{Align2, Id, Role, ScrollArea, Sense, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::{View, cut, ink, on_row, scrolled, weak};
use crate::playback::Playback;
use crate::viewer::Model;

/// The most characters shown of one line.
const SHOWN: usize = 500;
/// The width of the mark column in characters: `NOT JUDGED`.
const MARK: usize = 10;

pub(super) fn show(ui: &mut Ui, model: &mut Model, view: &mut View) {
    let font = TextStyle::Monospace.resolve(ui.style());
    let (row_h, char_w) = ui.fonts_mut(|f| (f.row_height(&font), f.glyph_width(&font, '0')));
    let rows = model.lines().len();
    let digits = rows.max(1).to_string().len();
    let mark_x = (digits + 2) as f32 * char_w;
    let code_x = mark_x + (MARK + 2) as f32 * char_w;
    let played = model.playback().and_then(Result::ok).and_then(Playback::line);
    let width = code_x + (model.width().min(SHOWN) + 8) as f32 * char_w;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = ScrollArea::both().id_salt("sim-program").auto_shrink([false, false]);
    if let Some(line) = view.to_line.take() {
        area = scrolled(area, ui, line.saturating_sub(1), rows, row_h);
    }
    area.show_rows(ui, row_h, rows, |ui, range| {
        let visuals = ui.visuals().clone();
        view.lines = range.clone();
        let width = width.max(ui.available_width());
        for i in range {
            let Some(text) = model.lines().get(i) else { break };
            let line = i + 1;
            let mark = model.mark(line);
            let selected = model.selected_line() == Some(line);
            let (rect, _) = ui.allocate_exact_size(vec2(width, row_h), Sense::hover());
            let response = ui.interact(rect, Id::unique(("sim-line", line)), Sense::click());
            let kind = mark.map(|m| m.kind.label().trim_end());
            let code = cut(text, SHOWN);
            let here = played == Some(line);
            response.widget_info(|| {
                let tool = if here { "tool here, " } else { "" };
                let label = format!("{tool}line {line} {} {code}", kind.unwrap_or_default());
                WidgetInfo::selected(Role::Button, true, selected, label)
            });
            if selected {
                ui.painter().rect_filled(rect, 0.0, visuals.selection.bg_fill);
            }
            let paint = |x: f32, text: &str, colour| {
                let colour = on_row(&visuals, selected, colour);
                ui.painter().text(pos2(rect.left() + x, rect.top()), Align2::LEFT_TOP, text, font.clone(), colour);
            };
            paint(0.0, &format!("{line:>digits$}"), weak(&visuals));
            if let (Some(m), Some(kind)) = (mark, kind) {
                paint(mark_x, kind, ink(&visuals, m.kind));
            }
            paint(code_x, &code, visuals.text_color());
            // The move at the playhead: a mark and a frame, not the fill of
            // the selection.
            if here {
                paint(mark_x - 1.5 * char_w, ">", visuals.text_color());
                let ink = on_row(&visuals, selected, visuals.text_color());
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, ink), egui::StrokeKind::Inside);
            }
            if response.clicked()
                && let Some(finding) = model.select_line(line)
            {
                view.to_finding = Some(finding);
                ui.ctx().request_repaint();
            }
        }
    });
}
