//! The open group menu under the ribbon (#5889: every group's label opens
//! a list of all its commands; first the folded section's door, M6.2),
//! split from panes.rs (#4393, the 400-line law); our own design notes.

use egui::{Rect, Sense, Ui, Vec2};

use crate::state::State;

use crate::egui_app::painted;
use crate::egui_app::theme::Tokens;

use super::TYPES;
use super::cmd::{Cmd, label_of, setup_named, tip_of};
use super::gates::{enabled, follow_gate, toggled};
use super::ribbon_menus::MenuKey;
use super::ribbon_row::GroupDrawn;
use super::run::{run_cmd, toggle_pin};

/// One open group menu, pure geometry (M6.2): the label that owns it and
/// its rows, in GLOBAL coordinates, in the group's own order.
pub(in crate::egui_app) struct Drop {
    pub key: MenuKey,
    pub button: Rect,
    pub rows: Vec<(Cmd, Rect)>,
}

/// The menu of `group` inside `strip` (the window's width): one theme row
/// per command. Under the group's label it lists all of them; `at_more`,
/// under the "More" button, only those without a button in the row. It
/// always hangs below the ribbon row.
pub(in crate::egui_app) fn drop_of(group: &GroupDrawn, strip: Rect, pal: &Tokens, at_more: bool) -> Option<Drop> {
    let label = group.label?;
    let more = group.more.filter(|_| at_more);
    let button = more.map_or(label, |m| Rect::from_min_max(m.min, egui::pos2(m.right(), label.bottom())));
    let g = pal.dropdown();
    let width = g.fit_width(g.menu_width, strip.width());
    // Under the name, which stands in the middle of a wide group.
    let start = if more.is_some() { button.left() } else { button.left().max(button.center().x - width / 2.0) };
    let left = g.fit_left(start, strip, width);
    let cmds = if more.is_some() { &group.rest } else { &group.cmds };
    let rows = cmds
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let top = button.bottom() + g.gap + k as f32 * pal.row_height;
            (*c, Rect::from_min_size(egui::Pos2::new(left, top), Vec2::new(width, pal.row_height)))
        })
        .collect();
    Some(Drop { key: group.key, button, rows })
}

/// The text of a menu row: the full name of a kind, the name of a setup, or
/// the command's label.
pub(in crate::egui_app) fn row_text(c: Cmd, state: &State) -> String {
    match c {
        Cmd::Create(i) => TYPES.get(i).copied().unwrap_or("op").to_owned(),
        Cmd::Activate(n) => setup_named(state, n).unwrap_or_default(),
        other => label_of(other).to_owned(),
    }
}

/// The open group menu's dropdown, drawn by `ribbon` after the row.
/// `was_open`: it was open at the start of the frame (a press that opened
/// it is not an outside press). Returns true when the menu closes.
pub(super) fn section_drop(ui: &mut Ui, state: &mut State, pal: &Tokens, base: egui::Id, drop: &Drop, was_open: bool) -> bool {
    let mut close = false;
    // One Area at foreground order (egui's popup layer), anchored under
    // the group's label. Every rect is global (`drop_of`), and egui paints
    // and hit-tests this ui in global coords too; the Area adds only the
    // layer, so a press on a row belongs to the row, never to the button
    // it happens to cover.
    let g = pal.dropdown();
    let top = drop.rows.first().map_or(drop.button.left_bottom(), |(_, r)| r.min);
    let width = drop.rows.first().map_or(0.0, |(_, r)| r.width());
    let panel = Rect::from_min_size(
        top, Vec2::new(width, drop.rows.len() as f32 * pal.row_height),
    );
    let mut hit: Option<Cmd> = None;
    let mut gated_row: Option<Cmd> = None;
    let mut pinned_row: Option<usize> = None;
    let rows = &drop.rows;
    egui::Area::new(base.with(("drop", format!("{:?}", drop.key))))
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
            for (k, (cmd, r)) in rows.iter().enumerate() {
                let resp = ui.interact(*r, base.with(("drop-row", k)), Sense::click());
                if resp.hovered() {
                    p.rect_filled(*r, 0.0, pal.field_hover);
                }
                let en = enabled(*cmd, state);
                let label = row_text(*cmd, state);
                // The rows of the setups say which one is active.
                let on = matches!(cmd, Cmd::Activate(_)).then(|| toggled(*cmd, state));
                if on == Some(true) && !resp.hovered() {
                    p.rect_filled(*r, 0.0, pal.selection_bg);
                }
                painted::menu_item(&resp, &label, en, on);
                // The kind's own glyph at the row's left edge,
                // in the row's ink - the door lists operations
                // the way the tree shows them. Headless frames
                // (no icon set) keep the theme's row padding;
                // the icon's inset, size and label clearance
                // come from the same menu metrics (#2065).
                let ink = if en { pal.text } else { pal.text_faint };
                let mut text_x = g.pad_x;
                if let Cmd::Create(i) = *cmd
                    && let (Some(set), Some(info)) = (
                        crate::egui_app::icons::IconSet::from_ctx(ui.ctx()),
                        camcraft_app::operation::KindInfo::ALL.get(i),
                    )
                    && let Some(tex) = set.texture(crate::egui_app::op_icons::op_icon(info.ty))
                {
                    text_x = g.icon_text_x;
                    let icon_rect = Rect::from_center_size(
                        egui::Pos2::new(r.left() + g.clip_inset_x + g.icon_px * 0.5, r.center().y),
                        Vec2::splat(g.icon_px),
                    );
                    p.image(
                        tex.id(),
                        icon_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        ink,
                    );
                }
                p.text(
                    r.left_center() + Vec2::new(text_x, 0.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(pal.font_row),
                    ink,
                );
                // Read the click flags before
                // `on_hover_text` moves the response -
                // the cell law again, one line lower. The
                // hint on a row is the bar's tip for the
                // same command: what it creates, or why
                // it cannot yet.
                let clicked = resp.clicked();
                let secondary = resp.secondary_clicked();
                resp.on_hover_text(tip_of(*cmd, state));
                if secondary
                    && let Cmd::Create(i) = *cmd
                {
                    pinned_row = Some(i);
                }
                if clicked {
                    if en {
                        hit = Some(*cmd);
                    } else {
                        gated_row = Some(*cmd);
                    }
                }
            }
        });
    if let Some(i) = pinned_row {
        toggle_pin(state, i);
    }
    if let Some(c) = hit {
        close = true;
        run_cmd(c, state);
    } else if let Some(c) = gated_row {
        // The dark row answered: the refusal named on the
        // status line, the door closed on the way out. A
        // click into silence is what made the folded
        // ribbon read as dead - this branch is why it
        // never is.
        close = true;
        follow_gate(c, state);
    } else if was_open {
        // Primary press anywhere outside the door and its
        // rows closes it (egui's popup law, hand-drawn
        // because the panel is geometry, not a Widget). A
        // press that already toggled a door this frame
        // (`was_open` false) is the new
        // door's own business.
        let outside = ui.input(|i| {
            i.pointer.button_pressed(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_none_or(|p| {
                    !drop.button.expand(g.gap).contains(p)
                        && !drop.rows.iter().any(|(_, r)| r.contains(p))
                })
        });
        if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
    }
    close
}
