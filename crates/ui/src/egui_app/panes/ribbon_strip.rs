//! The ribbon: one card with one labelled row (flow v1 2.2, slice 21) in the
//! SolidCraft kit's ribbon row (#5889). Left to right: the machine type
//! button when its preference is on (flow v2 D32), Setup, the operation
//! families of the active setup's machine, and Run at a fixed place at the
//! right (flow slice 20). A folded ribbon shows the names of the groups only.
//! Our own design notes (flow v1 2.2, flow v2 4.2).

use egui::{Rect, Sense, Ui};
use solidcraft_ui_kit::ribbon as kit;

use crate::ribbon_tabs::Family;
use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::Tokens;
use crate::egui_app::workspace::card_shadow;

use super::cmd::Cmd;
use super::ribbon_fit::{FamilyWidths, shown};
use super::ribbon_menus::{group_menus, open_menu};
use super::ribbon_row::{RowDrawn, row, width_of, widths_of};
use super::row_plan::{RowFacts, left_groups, run_group};

/// The gap between the ribbon card and the window's side edges: the
/// central panel's side margin, so the ribbon card and the cards under it
/// line up (revD).
const CARD_SIDE: f32 = 8.0;
/// The gap above and below the ribbon card.
pub(in crate::egui_app) const RIBBON_GAP_Y: f32 = 2.0;
/// The kit row keeps 4 points free at its right end (`ribbon::show`); half a
/// point more, so that a rounding never makes the kit narrow a full row.
const ROW_TAIL: f32 = 4.5;

/// The ribbon panel's height: the card (the kit's labelled group height at
/// each window size; folded, the names of the groups) and `RIBBON_GAP_Y`
/// above and below it.
#[must_use]
pub fn ribbon_panel_h(pal: &Tokens, folded: bool) -> f32 {
    2.0 * RIBBON_GAP_Y + if folded { pal.ribbon_tab_h } else { kit::GROUP_HEIGHT }
}

/// The ribbon card inside the panel rect `panel`.
#[must_use]
fn card_rect(panel: Rect) -> Rect {
    Rect::from_min_max(
        egui::Pos2::new(panel.left() + CARD_SIDE, panel.top() + RIBBON_GAP_Y),
        egui::Pos2::new(panel.right() - CARD_SIDE, panel.bottom() - RIBBON_GAP_Y),
    )
}

/// The ribbon: the ground of the panel, then one card with the shadow,
/// the corner radius and the rim of the Browser and Properties cards
/// (`workspace::cards`), and in it the row.
pub fn ribbon(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    let panel = Rect::from_min_size(ui.cursor().min, ui.available_size());
    let rect = card_rect(panel);
    {
        let p = ui.painter();
        p.rect_filled(panel, 0.0, pal.viewport);
        let r = egui::CornerRadius::same(pal.radius_window);
        p.add(egui::Shape::Rect(card_shadow(pal).as_shape(rect, r)));
        p.rect(rect, r, pal.ink, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
    }
    let base = ui.scope_id().with("ribbon");
    // #5499: S puts the focus in the command search (no text field typing).
    super::ribbon_search_ui::take_key(ui, state);
    let was_open = open_menu(ui, state, base);
    let facts = RowFacts::read(state);
    let left = super::mode_button::mode(ui, state, pal, rect);
    let room = Rect::from_min_max(egui::pos2(left, rect.top()), rect.max);
    let drawn = if state.ribbon_view.folded {
        super::ribbon_fold::row(ui, state, base, room, &facts)
    } else {
        rows(ui, state, (pal, icons, base), room, &facts)
    };
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(DRAWN_KEY), drawn.clone()));
    group_menus(ui, state, pal, base, &drawn, panel, was_open);
    ui.allocate_rect(panel, Sense::hover());
}

/// Run at a fixed place at the right of `body` (a second kit row, as flow v1
/// 2.2 says the kit allows), and the other groups in the room left of it,
/// each family with as many kinds as fit. One `RowDrawn` for both, so that
/// the group menus and the tests see one row.
fn rows(ui: &mut Ui, state: &mut State, (pal, icons, base): (&Tokens, Option<&IconSet>, egui::Id), body: Rect, facts: &RowFacts) -> RowDrawn {
    let painter = ui.painter().clone();
    let run = run_group();
    let run_panel = kit::panel_width(&widths_of(&painter, &run));
    let run_w = run_panel + kit::PANEL_GAP + ROW_TAIL + 0.5;
    let split = (body.right() - run_w).max(body.left());
    let left = Rect::from_min_max(body.min, egui::pos2(split, body.bottom()));
    let right = Rect::from_min_max(egui::pos2(split, body.top()), body.max);
    let setup_w = left_groups(facts, &[]).first().map_or(0.0, |g| kit::panel_width(&widths_of(&painter, g)) + kit::PANEL_GAP);
    let counts = fitted(ui, &facts.families, left.width() - ROW_TAIL - setup_w);
    let mut drawn = row(ui, state, pal, icons, base, left, &left_groups(facts, &counts));
    ui.painter().line_segment(
        [egui::pos2(split, body.top() + 4.0), egui::pos2(split, body.bottom() - 3.0)],
        solidcraft_theme::Tokens::get().tertiary_border(pal.border),
    );
    let pinned = ui
        .push_id("ribbon-run", |ui| {
            // The kit draws a separator after each group; Run ends the card,
            // so its own would stand beside the card's rim.
            let end = split + run_panel - 1.0;
            ui.set_clip_rect(ui.clip_rect().intersect(Rect::everything_left_of(end)));
            row(ui, state, pal, icons, base, right, std::slice::from_ref(&run))
        })
        .inner;
    drawn.cells.extend(pinned.cells);
    drawn.groups.extend(pinned.groups);
    drawn
}

/// The last fit and what it was made from.
#[derive(Clone)]
struct Fitted {
    families: Vec<Family>,
    room: f32,
    font: f32,
    scale: f32,
    counts: Vec<usize>,
}

/// How many kinds each family shows in `room` points. The text is measured
/// again only when an input changed (crates/ui/AGENTS.md "Frame cost").
fn fitted(ui: &Ui, families: &[Family], room: f32) -> Vec<usize> {
    let key = egui::Id::unique("camcraft.ribbon.fit");
    let font = solidcraft_theme::Tokens::get().font_body;
    let scale = ui.ctx().pixels_per_point();
    let same = |f: &Fitted| f.families == families && [f.room, f.font, f.scale].map(f32::to_bits) == [room, font, scale].map(f32::to_bits);
    if let Some(f) = ui.data(|d| d.get_temp::<Fitted>(key)).filter(same) {
        return f.counts;
    }
    let p = ui.painter();
    let widths: Vec<FamilyWidths> = families
        .iter()
        .map(|f| FamilyWidths { kinds: f.kinds.iter().map(|i| width_of(p, Cmd::Create(*i))).collect(), first: f.first })
        .collect();
    let more = families.first().map_or(0.0, |f| width_of(p, Cmd::More(f.section)));
    let counts = shown(&widths, more, room);
    #[cfg(test)]
    ui.data_mut(|d| *d.get_temp_mut_or_default::<u64>(egui::Id::unique(FITS_KEY)) += 1);
    ui.data_mut(|d| d.insert_temp(key, Fitted { families: families.to_vec(), room, font, scale, counts: counts.clone() }));
    counts
}

/// The egui memory key of the last drawn row (tests read it).
#[cfg(test)]
pub(in crate::egui_app) const DRAWN_KEY: &str = "camcraft.ribbon.drawn";
/// The egui memory key of the number of fits made (tests read it).
#[cfg(test)]
pub(in crate::egui_app) const FITS_KEY: &str = "camcraft.ribbon.fits";
