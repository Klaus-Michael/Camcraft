//! The move-type key card (#5505, revD slice 11): a small card at the
//! view's top-left that lists the move kinds of the toolpaths the view
//! shows - a sample of the kind's line in its path colour and its name -
//! so the path colours read like a map key.
//!
//! Provenance: our own viewport legend (a key for coloured lines, as on a
//! drawing or a map), written for the revD mockups of this project; no
//! vendor material consulted.
//!
//! View state only: it reads the shown paths (`path_overlay`) and the
//! viewer's palette, and writes nothing. It shares the card's look and
//! place with the heights key (`heights_key`) and yields to it: while an
//! operation's Heights group is open the heights key stands there and this
//! card is not drawn. The ink is the path ink (`path_lines::move_colour`),
//! a token group apart from the height-plane colours (decision 4 of
//! 2026-11-28). A rapid draws dashed (`viewport::dashed`), so its sample is dashed.

use camcraft_app::cl::MoveKind;

use super::heights_key::{self as hk, GAP, INSET, PAD, ROW_GAP, SWATCH, SWATCH_GAP, TOP_INSET};
use crate::state::State;

/// The accessible name of the card.
pub(crate) const KEY_LABEL: &str = "Move types key";
/// The card's title; the card shows it in capitals, as revD.
pub(crate) const KEY_TITLE: &str = "Move types";

/// One row of the key: the kind's path colour and its name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub kind: MoveKind,
    pub rgb: [f32; 3],
    pub name: &'static str,
}

/// The row name of a move kind.
#[must_use]
pub(crate) fn kind_name(kind: MoveKind) -> &'static str {
    match kind {
        MoveKind::Feed => "Feed",
        MoveKind::Plunge => "Plunge",
        MoveKind::Rapid => "Rapid",
    }
}

/// The key's rows: one for each move kind of the shown paths, in the
/// order Feed, Plunge, Rapid. No shown path, or an open Heights group
/// (the heights key wins), gives no rows and no card.
#[must_use]
pub(crate) fn rows(state: &State) -> Vec<Row> {
    if !crate::interact::height_planes(state).is_empty() || !crate::radial_view::heights(state).is_empty() {
        return Vec::new();
    }
    let pal = super::colorvision::palette_of(&state.session_prefs);
    crate::path_overlay::shown_move_kinds(state)
        .into_iter()
        .map(|kind| Row { kind, rgb: crate::path_lines::move_colour(pal, kind, false, 1.0), name: kind_name(kind) })
        .collect()
}

/// The title as painted: capitals.
#[must_use]
pub(crate) fn title_text() -> String {
    KEY_TITLE.to_uppercase()
}

/// The card's rect for a measured title and measured row names: at the
/// view's top-left, its top at `top`. None when it would leave the pane,
/// meet the view cube or reach down to the Display pill.
#[must_use]
pub(crate) fn card_rect(
    pane: egui::Rect,
    top: f32,
    title: egui::Vec2,
    names: &[egui::Vec2],
    cube: Option<egui::Rect>,
    pill: egui::Rect,
) -> Option<egui::Rect> {
    let name_w = names.iter().map(|n| n.x).fold(0.0_f32, f32::max);
    let rows_h: f32 = names.iter().map(|n| n.y + ROW_GAP).sum();
    let w = 2.0 * PAD + title.x.max(SWATCH + SWATCH_GAP + name_w);
    let h = 2.0 * PAD + title.y + ROW_GAP + rows_h;
    let r = egui::Rect::from_min_size(egui::pos2(pane.min.x + INSET, top), egui::vec2(w, h));
    let clear = |o: egui::Rect| !r.expand(GAP).intersects(o);
    let inside = r.max.x <= pane.max.x && r.max.y <= pane.max.y;
    (inside && cube.is_none_or(clear) && clear(pill)).then_some(r)
}

/// Paint the card over the view `pane` and return its rect, or None when
/// no path shows, the Heights group is open or the pane has no room.
pub(crate) fn paint(
    ui: &egui::Ui,
    pane: egui::Rect,
    state: &State,
    cube: Option<egui::Rect>,
    pill: egui::Rect,
    font: &egui::FontId,
) -> Option<egui::Rect> {
    let rows = rows(state);
    if rows.is_empty() {
        return None;
    }
    let pal = super::theme::current();
    let ink = hk::card_ink(&pal);
    let lay = |t: String, c: egui::Color32| ui.ctx().fonts_mut(|f| f.layout_no_wrap(t, font.clone(), c));
    let title = lay(title_text(), ink.title);
    let names: Vec<_> = rows.iter().map(|r| lay(r.name.to_string(), ink.text)).collect();
    let sizes: Vec<_> = names.iter().map(|n| n.size()).collect();
    let top = pane.top() + TOP_INSET;
    let card = card_rect(pane, top, title.size(), &sizes, cube, pill)?;
    let painter = ui.painter_at(pane);
    let radius = f32::from(pal.radius_window);
    painter.rect_filled(card, radius, ink.fill);
    painter.rect_stroke(card, radius, egui::Stroke::new(1.0, ink.edge), egui::StrokeKind::Inside);
    let x = card.min.x + PAD;
    let mut y = card.min.y + PAD;
    let title_h = title.size().y;
    painter.galley(egui::pos2(x, y), title, ink.title);
    y += title_h + ROW_GAP;
    for (row, name) in rows.iter().zip(names) {
        let h = name.size().y;
        let mid = y + h * 0.5;
        painter.extend(swatch(row, egui::pos2(x, mid)));
        painter.galley(egui::pos2(x + SWATCH + SWATCH_GAP, y), name, ink.text);
        y += h + ROW_GAP;
    }
    // Hover only: the viewport under the card keeps its pointer.
    let resp = ui.interact(card, ui.scope_id().with("viewport_move_key"), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, KEY_LABEL));
    Some(card)
}

/// The sample line of a row at `from`: whole, and dashed for a rapid, as the view draws it (#8695).
fn swatch(row: &Row, from: egui::Pos2) -> Vec<egui::Shape> {
    let to = egui::pos2(from.x + SWATCH, from.y);
    let stroke = egui::Stroke::new(2.0, hk::rgb8(row.rgb));
    if row.kind == MoveKind::Rapid {
        egui::Shape::dashed_line(&[from, to], stroke, SWATCH / 4.0, SWATCH / 6.0)
    } else {
        vec![egui::Shape::line_segment([from, to], stroke)]
    }
}

#[cfg(test)]
#[path = "move_key_tests.rs"]
mod tests;
