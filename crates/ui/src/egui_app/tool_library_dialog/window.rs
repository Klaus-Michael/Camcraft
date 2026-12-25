//! #5958 (part 3): the tool library window on SolidCraft's kit `Window`.
//! The kit draws the card, its title row with the close button, the
//! scrolled body and the footer band; CamCraft draws inside them: the
//! header row (the way back, the name, the Cutting tools | Holders tabs)
//! and the page in the body, the hint and the page's buttons in the
//! footer's left slot (`frame`).
//! The page keeps CamCraft's style and a height of its own (as the old
//! window's default size), not the kit body's whole height, so the card
//! opens on the screen and the editor's inner scroll areas keep the room
//! and the rows they had.
//! Provenance: our own window over the kit's public `Window` API
//! (`show_with_left`); no HSMWorks material involved.

use std::cell::RefCell;

use egui::{Id, Ui};

use super::{TITLE, act, frame, page, width};
use crate::state::State;

/// The old window's footer row, now in the kit's footer band: the page
/// keeps the height that the old window gave it.
const FOOT_ROW: f32 = 34.0;

/// The page's height on a screen `screen_h` tall: the old window's default
/// height (70 % of the screen, at least 320) less the footer row.
#[must_use]
pub(crate) fn page_height(screen_h: f32) -> f32 {
    ((screen_h * 0.7).max(320.0) - FOOT_ROW).max(160.0)
}

/// Draw the window when it is open (`state.tool_library` is `Some`).
/// The kit's close is the window's close; Escape and Enter belong to the
/// page (the kit window has no action of its own, so neither picks one).
/// Closing is view state, nothing is queued.
pub(crate) fn tool_library_window(ctx: &egui::Context, state: &mut State) {
    crate::egui_app::layout::shelf_popup::sync(ctx, state);
    if state.tool_library.is_none() {
        state.guided_tool = None;
        return;
    }
    super::super::icons::ensure_kit_icons();
    let screen = ctx.viewport_rect();
    let (w, left) = width(screen);
    let t = solidcraft_theme::Tokens::get();
    // The kit's width is the card's outer width; the old window was `w`
    // wide inside its 1 pt hairline on each side.
    let cards = ((w + 2.0) / t.form_card_width.max(1.0)).max(1.0);
    let page_h = page_height(screen.height());
    // The card's height: the kit's title row, body margins and footer
    // around the page. It opens at 15 % of the screen, higher if the
    // screen is short, so the whole card is on the screen.
    let card_h = t.form_header_height + t.space_12 * 2.0 + page_h + t.form_footer_height + 8.0;
    let top = (screen.top() + 0.15 * screen.height()).min(screen.bottom() - card_h).max(screen.top());
    // The tool editor's draft follows the document before the header and
    // the footer read it (a cheap swap; the rows read it again later).
    let gone = state.with_library_draft(|state, _| !state.tool_ui.exists).unwrap_or(false);
    if gone {
        state.close_tool_in_library();
    }
    if let Some(face) = frame::face(state) {
        show(ctx, state, &face, (cards, left, top, page_h));
    }
    super::delete_prompt::show(ctx, state);
    super::delete_prompt::show_tool(ctx, state);
    super::leave_prompt::show(ctx, state);
    super::super::guided_tool::window(ctx, state);
    super::indexable_mill::window(ctx, state);
}

/// The kit window around the page `face`, placed and sized by `at`
/// (cards wide, left, top, the page's height); then what was asked.
fn show(ctx: &egui::Context, state: &mut State, face: &frame::Face, at: (f32, f32, f32, f32)) {
    let (cards, left, top, page_h) = at;
    // The body draws the page; the footer's left slot draws the buttons
    // after it. Each closure takes the state in turn.
    let cell = RefCell::new(state);
    let asks = RefCell::new((None, None));
    let (closed, _) = solidcraft_ui_kit::Window::new(Id::unique("tool-library"), "", TITLE)
        .cards(cards)
        .placed(egui::Align2::LEFT_TOP, egui::pos2(left, top))
        .actions("", "", None)
        .show_with_left(
            ctx,
            true,
            |ui| {
                if let Ok(mut s) = cell.try_borrow_mut() {
                    host_style(ui);
                    let head = body(ui, &mut s, page_h);
                    if let Ok(mut a) = asks.try_borrow_mut() {
                        a.0 = head;
                    }
                }
            },
            |ui| {
                if let Ok(mut s) = cell.try_borrow_mut()
                    && let Some((face, draft)) = footer_face(&mut s)
                {
                    host_style(ui);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    let foot = frame::footer(ui, &s, &face, &draft);
                    if let Ok(mut a) = asks.try_borrow_mut() {
                        a.1 = foot;
                    }
                }
            },
        );
    let state = cell.into_inner();
    let (head, foot) = asks.into_inner();
    let ask = if closed { Some(frame::Ask::Close) } else { head.or(foot) };
    if let Some(ask) = ask {
        act(state, face, ask);
    }
}

/// The kit window draws its body and footer in the kit's control style
/// (28 pt rows). The tool library's page is a dense editor with columns
/// and scroll areas of a fixed height: in the kit's rows it outgrew them,
/// and rows, menus and Apply buttons fell out of their scroll areas, where
/// they take no clicks (the cause of the part 2 failures). So the page and
/// the footer row keep CamCraft's own style, as they had in the old window.
fn host_style(ui: &mut Ui) {
    ui.set_style(ui.ctx().global_style());
}

/// The face and the draft facts that the footer reads.
fn footer_face(state: &mut State) -> Option<(frame::Face, frame::Draft)> {
    let mut face = frame::face(state)?;
    let draft = frame::Draft { changed: super::component_edit::changed(state), holder_refusal: super::holder_form::refusal(state) };
    if let frame::Face::UserHolder { users, .. } = &mut face {
        *users = super::holder_form::users(state).len();
    }
    Some((face, draft))
}

/// #4334: the header row, then the page under it, in a block `page_h`
/// tall (or the room the kit body gives, if less). The tool editor's
/// refusal stands under the page. Gives the header's ask.
fn body(ui: &mut Ui, state: &mut State, page_h: f32) -> Option<frame::Ask> {
    let face = frame::face(state)?;
    let size = egui::vec2(ui.available_width(), page_h.min(ui.available_height()).max(0.0));
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(size);
        let band = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 4));
        let head = egui::Panel::top("tool_library_head").frame(band).show(ui, |ui| frame::header(ui, state, &face)).inner;
        if frame::shows_refusal(state, &face) {
            egui::Panel::bottom("tool_library_refusal").frame(band).show(ui, |ui| frame::refusal(ui, state));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 6))).show(ui, |ui| page(ui, state));
        head
    })
    .inner
}
