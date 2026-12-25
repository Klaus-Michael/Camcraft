//! The findings list of the window (#2587): one row of two lines for each
//! finding (kind, check and NC lines, then the message), and the selected
//! message below it. Only the visible rows are laid out.
//! Provenance: our own list over egui's virtual scroll area.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Id, Role, ScrollArea, Sense, TextFormat, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::{View, cut, ink, on_row, scrolled, weak};
use crate::check::report::{Finding, NcLines};
use crate::viewer::Model;

/// The most characters of a message in a row, and below the list.
const IN_ROW: usize = 200;
const BELOW: usize = 4000;

/// The NC lines of a finding in words, a long list shortened.
fn lines_of(f: &Finding) -> String {
    match &f.lines {
        None => "no line".to_owned(),
        Some(NcLines::One(l)) => format!("line {l}"),
        Some(NcLines::Block(a, b)) => format!("lines {a}-{b}"),
        Some(NcLines::List(v)) => {
            let shown: Vec<String> = v.iter().take(6).map(ToString::to_string).collect();
            let more = v.len().saturating_sub(shown.len());
            let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
            format!("lines {}{tail}", shown.join(", "))
        }
    }
}

fn head(f: &Finding) -> String {
    let kind = f.kind.label().trim_end();
    match &f.check {
        Some(check) => format!("{kind}  {check}  ({})", lines_of(f)),
        None => kind.to_owned(),
    }
}

pub(super) fn show(ui: &mut Ui, model: &mut Model, view: &mut View) {
    egui::Panel::bottom("sim-selected").default_size(120.0).resizable(true).show(ui, |ui| {
        ScrollArea::vertical().id_salt("sim-selected").auto_shrink([false, false]).show(ui, |ui| {
            match model.selected().and_then(|i| model.findings().get(i)) {
                Some(f) => {
                    ui.colored_label(ink(ui.visuals(), f.kind), head(f));
                    ui.label(cut(&f.message, BELOW).as_ref());
                }
                None => {
                    ui.colored_label(weak(ui.visuals()), "Select a finding or a marked line.");
                }
            }
        });
    });
    let font = TextStyle::Body.resolve(ui.style());
    let line_h = ui.fonts_mut(|f| f.row_height(&font));
    let row_h = 2.0 * line_h + 4.0;
    let rows = model.findings().len();
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = ScrollArea::vertical().id_salt("sim-list").auto_shrink([false, false]);
    if let Some(finding) = view.to_finding.take() {
        area = scrolled(area, ui, finding, rows, row_h);
    }
    area.show_rows(ui, row_h, rows, |ui, range| {
        let visuals = ui.visuals().clone();
        view.findings = range.clone();
        for i in range {
            let Some(f) = model.findings().get(i) else { break };
            let selected = model.selected() == Some(i);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
            let response = ui.interact(rect, Id::unique(("sim-finding", i)), Sense::click());
            let (head, message) = (head(f), cut(&f.message, IN_ROW));
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, format!("{head} {message}")));
            let painter = ui.painter_at(rect);
            if selected {
                painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
            }
            // One row each, ending in an ellipsis where the panel is too narrow.
            let paint = |y: f32, text: &str, colour| {
                let format = TextFormat::simple(font.clone(), on_row(&visuals, selected, colour));
                let mut job = LayoutJob::single_section(text.to_owned(), format);
                job.wrap = TextWrapping::truncate_at_width(rect.width());
                let galley = painter.layout_job(job);
                painter.galley(pos2(rect.left(), rect.top() + y), galley, visuals.text_color());
            };
            paint(0.0, &head, ink(&visuals, f.kind));
            paint(line_h, &message, visuals.text_color());
            if response.clicked() {
                view.to_line = model.select_finding(i);
                ui.ctx().request_repaint();
            }
        }
    });
}
