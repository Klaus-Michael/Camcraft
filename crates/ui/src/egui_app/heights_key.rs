//! The heights key card (#5231, revD slice 5): a small card at the view's
//! top-left that lists each height plane of the open operation - a sample
//! of its line in the plane's colour, its name and its value - so the
//! levels read like a map key and not only as tags in the scene.
//!
//! Provenance: our own viewport legend (a key for coloured levels, as on a
//! drawing or a map), written for the revD mockups of this project; no
//! vendor material consulted.
//!
//! View state only: it reads `interact::height_planes` (the draft heights
//! that the scene draws) and writes nothing. The viewport tags show where
//! each plane is. This card shows the operation name and the plane values.
//! #7909: the values are in the frame of the operation page's height rows
//! (their one conversion, `heights_row::program_z`), and the title names it.
//! #8007: a height that is a radius about the rotation axis has no plane; its
//! row reads "R" and the radius, and the title names a frame only for the
//! rows that are a Z.

use crate::interact;
use crate::state::State;

/// The accessible name of the card.
pub(crate) const KEY_LABEL: &str = "Heights key";
/// The card's title; the open operation's name follows it. The card shows
/// it in capitals, as revD.
pub(crate) const KEY_TITLE: &str = "Heights";
/// #6441: the note under the rows while a shown operation's cached path is
/// not current. A state word and the action only; the reason is in the
/// Issues card.
pub(crate) const CACHED_NOTE: &str = "Cached path \u{b7} regenerate";
/// The card's inset from the view's left edge.
pub(crate) const INSET: f32 = 10.0;
/// The card's distance from the view's top edge (revD: about 20 px). A
/// folded side card stands above the view, not on it (#5888), so nothing
/// else moves the card down.
pub(crate) const TOP_INSET: f32 = 20.0;
pub(crate) const PAD: f32 = 8.0;
/// The line sample's length and its gap to the row's text.
pub(crate) const SWATCH: f32 = 18.0;
pub(crate) const SWATCH_GAP: f32 = 6.0;
pub(crate) const ROW_GAP: f32 = 3.0;
/// The gap between the name column and the value column.
const COL_GAP: f32 = 16.0;
/// The clear space to the view cube and the pill.
pub(crate) const GAP: f32 = 8.0;

/// One row of the key: the plane's line colour, its name and its value
/// with the document unit ("10.000 mm" style).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub rgb: [f32; 3],
    pub name: String,
    pub value: String,
}

/// The key's rows, top to bottom in the order the planes are listed: no
/// open operation (or a hidden one) gives no rows, and no card. Each value is
/// in the frame [`frame_name`] names. `paint` reads them through
/// `rows_of`, with the title, from one [`Shown`].
#[cfg(test)]
#[must_use]
pub(crate) fn rows(state: &State) -> Vec<Row> {
    rows_of(state, &Shown::of(state))
}

/// What the rows and the title both read, taken once per paint: the shown
/// operation's setup, whether the operation is tilted, and its planes.
struct Shown {
    setup: Option<String>,
    tilted: bool,
    planes: Vec<interact::HeightPlane>,
}

impl Shown {
    fn of(state: &State) -> Self {
        let tilted = crate::height_display::frame(state).ok().flatten().is_some_and(|f| !f.is_upright());
        Self { setup: interact::shown_setup(state), tilted, planes: interact::height_planes(state) }
    }
}

fn rows_of(state: &State, shown: &Shown) -> Vec<Row> {
    let u = state.units();
    let Shown { setup, tilted, planes } = shown;
    let program = |z: f64| if *tilted { z } else { super::heights_row::program_z(&state.world, setup.as_deref(), z).unwrap_or(z) };
    let mut rows: Vec<Row> = planes
        .iter()
        .map(|p| {
            // #7909: the program Z of the page's rows; a tilted value keeps
            // its distance along the tool axis.
            let mut value = crate::height_display::value_with_unit(state, program(p.z));
            if matches!(p.name, "Bottom" | "Cut")
                && let Some(stock) = state.op_ui.params.floor_stock().filter(|stock| *stock != 0.0)
            {
                value.push_str(" (Floor stock ");
                value.push_str(&camcraft_app::units::len_signed(stock, u, 2));
                value.push(')');
            }
            Row { rgb: p.rgb, name: p.name.to_string(), value }
        })
        .collect();
    let radii = crate::radial_view::heights(state);
    if !radii.is_empty() {
        rows.extend(radii.iter().map(|h| {
            let center = if h.ball_center { " (ball center)" } else { "" };
            let value = format!("R {} {}{center}", camcraft_app::units::len(h.radius, u, 2), u.suffix());
            Row { rgb: h.rgb(), name: h.name().to_string(), value }
        }));
        rows.sort_by_key(|r| crate::radial_view::slot_of(&r.name));
    }
    // #6367: the picked face beside the cut reference, under the Cut row.
    if let Some(at) = rows.iter().position(|r| r.name == "Cut")
        && let Some(pick) = heights_key_pick::row(state, setup.as_deref(), program)
    {
        rows.insert(at + 1, pick);
    }
    rows
}

/// #7909: the frame of the values, as the title names it: the setup's work
/// offset where the page's height rows claim one ("G54"), "world Z" where
/// they claim none; `None` for a tilted operation, whose values each say
/// "along tool axis", and when every row is a radius (#8007). `paint` reads
/// it through `frame_name_of`.
#[cfg(test)]
#[must_use]
pub(crate) fn frame_name(state: &State) -> Option<String> {
    frame_name_of(state, &Shown::of(state))
}

fn frame_name_of(state: &State, shown: &Shown) -> Option<String> {
    if shown.tilted || shown.planes.is_empty() {
        return None;
    }
    let setup = &shown.setup;
    Some(match super::heights_row::program_z(&state.world, setup.as_deref(), 0.0) {
        Some(_) => camcraft_app::setup::wcs_name(&state.world, setup.as_deref()),
        None => "world Z".to_owned(),
    })
}

/// The title as painted: capitals, the operation's name after a dot, then
/// the frame of the values (#7909) after another.
#[must_use]
pub(crate) fn title_text(op_name: &str, frame: Option<&str>) -> String {
    match frame {
        Some(frame) => format!("{KEY_TITLE} \u{b7} {op_name} \u{b7} {frame}"),
        None => format!("{KEY_TITLE} \u{b7} {op_name}"),
    }
    .to_uppercase()
}

/// The card's colours, from the theme's own tokens so the card follows the
/// theme: a dark card on the dark theme, a light one on the light theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardInk {
    pub fill: egui::Color32,
    pub edge: egui::Color32,
    pub title: egui::Color32,
    pub text: egui::Color32,
}

#[must_use]
pub(crate) fn card_ink(pal: &super::theme::Tokens) -> CardInk {
    CardInk { fill: pal.ink_alt, edge: pal.border, title: pal.text_dim, text: pal.text }
}

/// The x of a value galley of width `w` in a card: its right edge on the
/// card's right padding, so the values line up in one right-aligned column.
#[must_use]
pub(crate) fn value_x(card: egui::Rect, w: f32) -> f32 {
    card.max.x - PAD - w
}

/// The card's rect for a measured title and measured rows (name, value):
/// at the view's top-left, its top at `top` (screen y: revD's inset, or
/// below the left fold pill). None when it would leave the pane, meet the
/// view cube or reach down to the Display pill.
#[must_use]
pub(crate) fn card_rect(
    pane: egui::Rect,
    top: f32,
    title: egui::Vec2,
    rows: &[(egui::Vec2, egui::Vec2)],
    cube: Option<egui::Rect>,
    pill: egui::Rect,
) -> Option<egui::Rect> {
    // A line with no value (a detail, the note) runs across both columns.
    let widest = |w: &dyn Fn(&(egui::Vec2, egui::Vec2)) -> f32| rows.iter().map(w).fold(0.0_f32, f32::max);
    let name_w = widest(&|r| if r.1.x > 0.0 { r.0.x } else { 0.0 });
    let value_w = widest(&|r| r.1.x);
    let line_w = widest(&|r| if r.1.x > 0.0 { 0.0 } else { r.0.x });
    let rows_h: f32 = rows.iter().map(|r| r.0.y.max(r.1.y) + ROW_GAP).sum();
    let w = 2.0 * PAD + title.x.max(SWATCH + SWATCH_GAP + line_w.max(name_w + COL_GAP + value_w));
    let h = 2.0 * PAD + title.y + ROW_GAP + rows_h;
    let r = egui::Rect::from_min_size(egui::pos2(pane.min.x + INSET, top), egui::vec2(w, h));
    let clear = |o: egui::Rect| !r.expand(GAP).intersects(o);
    let inside = r.max.x <= pane.max.x && r.max.y <= pane.max.y;
    (inside && cube.is_none_or(clear) && clear(pill)).then_some(r)
}

pub(crate) fn rgb8(rgb: [f32; 3]) -> egui::Color32 {
    let c = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// Paint the card over the view `pane` and return its rect, or None when
/// no operation is open or the pane has no room for any form of it.
pub(crate) fn paint(
    ui: &egui::Ui,
    pane: egui::Rect,
    state: &State,
    cube: Option<egui::Rect>,
    pill: egui::Rect,
    font: &egui::FontId,
) -> Option<egui::Rect> {
    let shown = Shown::of(state);
    let rows = rows_of(state, &shown);
    if rows.is_empty() {
        return None;
    }
    let pal = super::theme::current();
    let ink = card_ink(&pal);
    let lay = |t: String, c: egui::Color32| ui.ctx().fonts_mut(|f| f.layout_no_wrap(t, font.clone(), c));
    let title = lay(title_text(&state.op_ui.name, frame_name_of(state, &shown).as_deref()), ink.title);
    // #6441: one more line under the rows, in the name column.
    let note = crate::path_stale::shown_stale_path(state).then(|| {
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        (lay(CACHED_NOTE.to_owned(), warn), warn)
    });
    let top = pane.top() + TOP_INSET;
    // #6367: the widest form of the rows that the view has room for.
    let (rows, cells, card) = heights_key_forms::forms(&rows).find_map(|lines| {
        let name_ink = |l: &heights_key_forms::Line| if l.rgb.is_some() { ink.text } else { ink.title };
        let cells: Vec<_> = lines.iter().map(|l| (lay(l.name.clone(), name_ink(l)), lay(l.value.clone(), ink.text))).collect();
        let mut sizes: Vec<_> = cells.iter().map(|(n, v)| (n.size(), v.size())).collect();
        if let Some((n, _)) = &note {
            sizes.push((n.size(), egui::Vec2::ZERO));
        }
        let card = card_rect(pane, top, title.size(), &sizes, cube, pill)?;
        Some((lines, cells, card))
    })?;
    let painter = ui.painter_at(pane);
    let radius = f32::from(pal.radius_window);
    painter.rect_filled(card, radius, ink.fill);
    painter.rect_stroke(card, radius, egui::Stroke::new(1.0, ink.edge), egui::StrokeKind::Inside);
    let mut y = card.min.y + PAD;
    let x = card.min.x + PAD;
    let title_h = title.size().y;
    painter.galley(egui::pos2(x, y), title, ink.title);
    y += title_h + ROW_GAP;
    for (row, (name, value)) in rows.iter().zip(cells) {
        let h = name.size().y.max(value.size().y);
        let mid = y + h * 0.5;
        if let Some(rgb) = row.rgb {
            painter.line_segment(
                [egui::pos2(x, mid), egui::pos2(x + SWATCH, mid)],
                egui::Stroke::new(2.0, rgb8(rgb)),
            );
        }
        painter.galley(egui::pos2(x + SWATCH + SWATCH_GAP, y), name, ink.text);
        let vx = value_x(card, value.size().x);
        painter.galley(egui::pos2(vx, y), value, ink.text);
        y += h + ROW_GAP;
    }
    if let Some((n, warn)) = note {
        painter.galley(egui::pos2(x + SWATCH + SWATCH_GAP, y), n, warn);
    }
    // Hover only: the viewport under the card keeps its pointer.
    let resp = ui.interact(card, ui.scope_id().with("viewport_heights_key"), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, KEY_LABEL));
    Some(card)
}

// #6367: the picked-face row beside the Cut row.
#[path = "heights_key_pick.rs"]
pub(crate) mod heights_key_pick;

// #6367: the narrower forms of the card.
#[path = "heights_key_forms.rs"]
mod heights_key_forms;

#[cfg(test)]
#[path = "heights_key_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "heights_key_frame_tests.rs"]
mod frame_tests;
