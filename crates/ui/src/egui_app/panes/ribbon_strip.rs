//! The ribbon strip: one card (#5500, revD) with the tab row, the active
//! workflow tab's groups in the SolidCraft kit's ribbon row (#5889), the
//! group menus and door dropdowns and the build badge, split from
//! panes.rs (#4393); our own design notes and the revD mockups of
//! 2026-11-29.

use egui::{Rect, Sense, Ui};
use solidcraft_ui_kit::ribbon as kit;

use crate::build_info;
use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::layout;
use crate::egui_app::theme::Tokens;
use crate::egui_app::workspace::card_shadow;

use super::cmd::Cmd;
use super::mode_tabs::tab_row;
use super::ribbon_layout::view_rows_of;
use super::ribbon_row::{MenuKey, RowDrawn, open_fixed, set_open_fixed};
use super::section_drop::{drop_of, section_drop};
use super::workflow::{door_tab, tab_plan};

/// The gap between the ribbon card and the window's side edges: the
/// central panel's side margin, so the ribbon card and the cards under it
/// line up (revD).
const CARD_SIDE: f32 = 8.0;
/// The gap above and below the ribbon card. revD shows 6 and 8; 2 keeps
/// the 1366 x 768 page laws (the Contour page's Boundary row above its
/// footer), which had 5 points of room for the whole card.
pub(in crate::egui_app) const RIBBON_GAP_Y: f32 = 2.0;

/// The window height from which the ribbon's buttons carry their labels
/// (#5889, decided by the UI owner on 2026-12-06): the kit's labelled row
/// (card 116) from 800 points, its icon-only row with tips (card 92)
/// below. The height is the window's as the shell sees it (a test
/// harness's 16-point frame margin already inside).
pub(in crate::egui_app) const LABELS_FROM_H: f32 = 800.0;

/// Whether the ribbon's buttons carry labels in a window `window_h` tall:
/// the one source of the 800-point switch, for the panel height and the row.
#[must_use]
pub fn ribbon_labels(window_h: f32) -> bool {
    window_h >= LABELS_FROM_H
}

/// The ribbon panel's height in a window `window_h` tall: the card (the
/// tab row and the kit's group height, labelled from `LABELS_FROM_H`) and
/// `RIBBON_GAP_Y` above and below it (the gap to the application bar and
/// to the cards under it).
#[cfg(test)]
#[must_use]
pub fn ribbon_panel_h(pal: &Tokens, window_h: f32) -> f32 {
    ribbon_panel_h_for(pal, window_h, false)
}

/// `ribbon_panel_h` with the fold state (#5499): a folded ribbon is its
/// tab row and the gaps; the view gains the rest.
#[must_use]
pub fn ribbon_panel_h_for(pal: &Tokens, window_h: f32, folded: bool) -> f32 {
    if folded {
        return pal.ribbon_tab_h + 2.0 * RIBBON_GAP_Y;
    }
    let group = if ribbon_labels(window_h) { kit::GROUP_HEIGHT } else { kit::ICON_GROUP_HEIGHT };
    pal.ribbon_tab_h + group + 2.0 * RIBBON_GAP_Y
}

/// The ribbon card inside the panel rect `panel`.
#[must_use]
pub(in crate::egui_app) fn card_rect(panel: Rect) -> Rect {
    Rect::from_min_max(
        egui::Pos2::new(panel.left() + CARD_SIDE, panel.top() + RIBBON_GAP_Y),
        egui::Pos2::new(panel.right() - CARD_SIDE, panel.bottom() - RIBBON_GAP_Y),
    )
}

/// The ribbon: the ground of the panel, then one card with the shadow,
/// the corner radius and the rim of the Browser and Properties cards
/// (`workspace::cards`). In the card, the tab row and the active tab's
/// groups in the kit's ribbon row (`ribbon_row`), labelled when `labels`
/// (`ribbon_labels` of the window height, the same call that sized the panel).
pub fn ribbon(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    icons: Option<&IconSet>,
    labels: bool,
) {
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
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    // Opening an operation selects the tab of its family (view state); a
    // door that is open stands on its own tab.
    let op = state.op_ui.name.clone();
    let kind = state.op_ui.params.kind();
    state.ribbon_view.follow(&op, kind);
    if let Some(tab) = door_tab(state) {
        state.ribbon_view.tab = Some(tab);
    }
    let band = Rect::from_min_max(
        rect.min,
        egui::Pos2::new(rect.right(), rect.top() + pal.ribbon_tab_h),
    );
    // #5499: S puts the focus in the command search (no text field typing).
    super::ribbon_search_ui::take_key(ui, state);
    // The tabs and their "»" door stop left of the search field and Fold.
    let right = band.right() - super::ribbon_search_ui::reserved_width(ui, pal, band);
    let tabs_right = tab_row(ui, state, pal, band, right);
    // #5499: the command search and Fold / Open stand at the band's right.
    super::ribbon_search_ui::right_end(ui, state, pal, icons, band, tabs_right + pal.item_spacing_x);
    // #5232: Settings, Home and Donate moved to the application bar.
    // #5955: the update notice is a kit toast over the view.
    // A folded ribbon is its tab row (#5499): no buttons, menus or doors.
    if state.ribbon_view.folded {
        super::mode_tabs::close_doors(state);
        set_open_fixed(ui, base, None);
        ui.allocate_rect(panel, Sense::hover());
        return;
    }
    let group_h = if labels { kit::GROUP_HEIGHT } else { kit::ICON_GROUP_HEIGHT };
    let body = Rect::from_min_size(egui::Pos2::new(rect.left(), band.bottom()), egui::Vec2::new(rect.width(), group_h));
    // The plan is read fresh every frame from the facts it is a function
    // of - the tab, the document's machine and its pins (M6.2). No cached
    // shape: a machine mount or an unpin cannot leave a stale group.
    let tab = state.ribbon_view.active(machine);
    let plan = tab_plan(tab, machine, &camcraft_app::ribbon::pinned_of(&state.world));
    let was_open = (state.ribbon_more.map(MenuKey::Section), open_fixed(ui, base).map(MenuKey::Fixed));
    let drawn = super::ribbon_row::row(ui, state, pal, icons, base, body, &plan, tab, labels);
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(DRAWN_KEY), drawn.clone()));
    group_menus(ui, state, pal, base, &drawn, panel, was_open);
    doors(ui, state, pal, base, &drawn, body);
    badge(ui, pal, base, body, drawn.right);
    ui.allocate_rect(panel, Sense::hover());
}

/// The egui memory key of the last drawn row (tests read it).
#[cfg(test)]
pub(in crate::egui_app) const DRAWN_KEY: &str = "camcraft.ribbon.drawn";
/// The egui memory key of the open group menu's rows (tests read it).
#[cfg(test)]
pub(in crate::egui_app) const DROP_KEY: &str = "camcraft.ribbon.drop";

/// The open group menu (#5889: every group's label opens all its
/// commands). Self-heal first: a menu whose group left the row (another
/// tab, a machine mount, the » menu) closes itself.
fn group_menus(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    base: egui::Id,
    drawn: &RowDrawn,
    panel: Rect,
    was_open: (Option<MenuKey>, Option<MenuKey>),
) {
    #[cfg(test)]
    ui.data_mut(|d| d.remove::<Vec<(Cmd, Rect)>>(egui::Id::unique(DROP_KEY)));
    if let Some(s) = state.ribbon_more
        && drawn.group_of(MenuKey::Section(s)).is_none()
    {
        state.ribbon_more = None;
    }
    if let Some(t) = open_fixed(ui, base)
        && drawn.group_of(MenuKey::Fixed(t)).is_none()
    {
        set_open_fixed(ui, base, None);
    }
    let open = state
        .ribbon_more
        .map(MenuKey::Section)
        .or_else(|| open_fixed(ui, base).map(MenuKey::Fixed));
    let Some(key) = open else {
        return;
    };
    let Some(drop) = drawn.group_of(key).and_then(|g| drop_of(g, panel, pal)) else {
        return;
    };
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(DROP_KEY), drop.rows.clone()));
    let was = was_open.0 == Some(key) || was_open.1 == Some(key);
    if section_drop(ui, state, pal, base, &drop, was) {
        match key {
            MenuKey::Section(s) if state.ribbon_more == Some(s) => state.ribbon_more = None,
            MenuKey::Section(_) => {}
            MenuKey::Fixed(_) => set_open_fixed(ui, base, None),
        }
    }
}

/// The View, Theme and recent-file doors' dropdowns, anchored on their
/// button, or on the group label or the » button that holds it.
fn doors(ui: &mut Ui, state: &mut State, pal: &Tokens, base: egui::Id, drawn: &RowDrawn, body: Rect) {
    let anchor = |c: Cmd| drawn.anchors.iter().find(|a| a.cmd == c).map(|a| a.rect);
    // The View door's dropdown (layout.rs): the panel toggles and the
    // layout reset, same popup law as the group menus.
    if state.ribbon_view_open {
        match anchor(Cmd::View) {
            None => {
                diag_warn!("ribbon: closing a view list whose button is gone");
                state.ribbon_view_open = false;
            }
            Some(button) => {
                let rows = view_rows_of(button, body, pal, state.debug_op_graph);
                layout::view_drop(ui, state, pal, base.with("view-drop"), button, &rows);
            }
        }
    }
    // The Theme door's dropdown (#441): the kit's menu popup, theme_door.rs.
    super::theme_door::draw(ui, state, base.with("theme-drop"), anchor(Cmd::Theme), body);
    // The recent-files lists under Open and Model (#662): recent_drop.rs.
    crate::egui_app::recent_drop::draw(ui, state, base.with("recent-drop"), &drawn.anchors, body);
}

/// The build badge right of the row, in what room the row leaves.
fn badge(ui: &mut Ui, pal: &Tokens, base: egui::Id, body: Rect, row_right: f32) {
    // The source/build label is the rightmost toolbar item. At small window
    // widths it contracts to version plus source, then version alone; the
    // full text remains available on hover.
    let badge_left = row_right + 8.0;
    let badge_rect = Rect::from_min_max(
        egui::Pos2::new(badge_left, body.top()),
        egui::Pos2::new(body.right() - 8.0, body.bottom()),
    );
    let lines = if badge_rect.width() >= 285.0 {
        Some(build_info::toolbar_lines(false))
    } else if badge_rect.width() >= 145.0 {
        Some(build_info::toolbar_lines(true))
    } else if badge_rect.width() >= 50.0 {
        Some((build_info::toolbar_version(), String::new()))
    } else {
        None
    };
    if let Some((top, bottom)) = lines {
        let (full_top, full_bottom) = build_info::toolbar_lines(false);
        ui.interact(badge_rect, base.with("build-info"), Sense::hover())
            .on_hover_text(format!("{full_top}\n{full_bottom}"));
        let painter = ui.painter().with_clip_rect(badge_rect);
        let y = badge_rect.center().y;
        painter.text(
            egui::Pos2::new(badge_rect.right(), y - 8.0),
            egui::Align2::RIGHT_CENTER,
            top,
            egui::FontId::proportional(pal.font_row),
            pal.text_dim,
        );
        if !bottom.is_empty() {
            painter.text(
                egui::Pos2::new(badge_rect.right(), y + 8.0),
                egui::Align2::RIGHT_CENTER,
                bottom,
                egui::FontId::proportional(pal.font_row),
                pal.text_dim,
            );
        }
    }
}
