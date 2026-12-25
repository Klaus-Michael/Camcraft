//! #7054: the post's card at the bottom centre of the view while a post is
//! checked: the kit's text, Cancel and progress controls. The first line is
//! the file, the time and Cancel; under it the stage of the check (#7054
//! S5) and the kit's meter. The meter is never full: a post that is
//! complete has no card.
//! Provenance: CamCraft’s UI over the SolidCraft kit.

use camcraft_app::posting::job::Stage;
use egui::{Align, FontId, Layout, Rect, TextWrapMode, Ui, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Button, Text, button, progress, text};

use super::progress_card::{card_frame, card_width};
use crate::egui_app::issues_card::jobs::clock;
use crate::post_job::PostProgress;
use crate::state::State;

/// The card's Cancel label.
pub(crate) const CANCEL_POST: &str = "Cancel post";
pub(crate) const CANCEL_SCOPE: &str = "Post job cancel";

pub(crate) fn focused_cancel_id() -> egui::Id {
    egui::Id::unique("focused-post-cancel")
}

/// "checking stock, operation 3 of 12": what the post does now.
pub(crate) fn stage_text(p: &PostProgress) -> String {
    if p.stopping {
        return "stopping - nothing is written".into();
    }
    if p.waiting {
        return "waiting for the cancelled check to stop".into();
    }
    match p.reading.stage {
        Stage::Copying => "copying the document".into(),
        Stage::Streams => "building streams".into(),
        Stage::Stock { at, of } => format!("checking stock, operation {at} of {of}"),
        Stage::Mount { of: 0 | 1, .. } => "running post".into(),
        Stage::Mount { at, of } => format!("running post, mount {at} of {of}"),
        Stage::File { at, of } => format!("running post, operation {at} of {of}"),
        Stage::Checked => "checks passed".into(),
        Stage::Writing => "writing".into(),
    }
}

/// The heights of the three lines, known before they are drawn.
fn line_heights(ui: &Ui) -> [f32; 3] {
    let t = Tokens::get();
    let words = ui.fonts_mut(|f| f.row_height(&FontId::proportional(t.font_label))).ceil();
    [t.control_height.max(ui.spacing().interact_size.y), words, t.space_6]
}

/// The three lines of a post: the file, the time and Cancel; the stage;
/// the meter. Returns whether Cancel was pressed.
pub(crate) fn post_row(ui: &mut Ui, p: &PostProgress, cancel: &str) -> bool {
    let [first, words, meter] = line_heights(ui);
    let width = ui.available_width();
    ui.vertical(|ui| {
        let stop = ui.allocate_ui(vec2(width, first), |ui| file_line(ui, p, cancel)).inner;
        ui.allocate_ui_with_layout(vec2(width, words), Layout::left_to_right(Align::Center), |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            text(ui, &stage_text(p), Text::Inline);
        });
        ui.allocate_ui(vec2(width, meter), |ui| progress(ui, cancel, p.reading.fraction()));
        stop
    })
    .inner
}

/// The time and Cancel keep their natural width; a long file name is cut.
/// A post that is stopping has no Cancel.
fn file_line(ui: &mut Ui, p: &PostProgress, cancel: &str) -> bool {
    let action = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        let cancel = (!p.stopping)
            .then(|| solidcraft_ui_kit::named_control(ui, CANCEL_SCOPE, |ui| button(ui, cancel, Button::Normal)));
        text(ui, &clock(p.secs), Text::Inline);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            text(ui, &p.name, Text::Inline);
        });
        cancel
    }).inner;
    let Some(action) = action else { return false };
    if action.enabled() && action.has_focus() {
        ui.ctx().data_mut(|data| data.insert_temp(focused_cancel_id(), action.id));
    }
    // Cancel owns a primary press on the visible button. Waiting for
    // release would leave time to publish a result during the gesture.
    let origin = ui.input(|input| input.pointer.primary_pressed().then(|| input.pointer.press_origin()).flatten());
    action.clicked() || action.enabled() && origin.is_some_and(|pos| {
        action.interact_rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(action.layer_id)
    })
}

/// Paint the card at the bottom centre of `free`, inside the window, and
/// return its rect.
pub(super) fn paint(ui: &mut Ui, free: Rect, state: &mut State) -> Option<Rect> {
    let p = state.post_progress()?;
    let screen = ui.ctx().content_rect();
    if !free.is_finite() || !screen.is_finite() {
        return None;
    }
    let width = card_width(free, screen);
    let frame = card_frame(ui);
    let margin = frame.total_margin().sum();
    let inner = (width - margin.x).max(0.0);
    // The lines' heights are known, so the card stands in its place from its
    // first frame and a quick press on Cancel does not miss it.
    let height = line_heights(ui).iter().sum::<f32>() + 2.0 * ui.spacing().item_spacing.y + margin.y;
    let left = (free.center().x - width * 0.5).clamp(screen.left(), (screen.right() - width).max(screen.left()));
    let top = (free.bottom() - height).clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
    let shown = egui::Area::new(egui::Id::unique("view-post-card"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, top))
        .show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner);
                post_row(ui, &p, CANCEL_POST)
            })
            .inner
        });
    if shown.inner {
        state.cancel_post();
    }
    Some(shown.response.rect)
}
