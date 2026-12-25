//! The machine type button (flow v2 4.2a, D32) at the left of the ribbon
//! row, with its list. A preference, off by default (`mode_pref`). It names
//! the machine type of the active setup; a pick changes that setup's machine.
//! Our own design notes (revD mockups of 2026-11-29, flow v2 4.2a).

use egui::{Pos2, Rect, Sense, Ui, Vec2};
use solidcraft_theme::{AccentRamp, TabAccent, Tokens as KitTokens};
use solidcraft_ui_kit::ribbon as kit;

use crate::machine_modes;
use crate::state::State;

use crate::egui_app::painted;
use crate::egui_app::theme::Tokens;

/// The AccessKit name prefix of the machine type button.
pub(in crate::egui_app) const MODE_NAME: &str = "Machine mode";

/// The height of the button inside the row.
const BUTTON_H: f32 = 28.0;

/// The accent of the ribbon's pressed buttons and open menus: the theme's.
pub(super) fn accent() -> TabAccent {
    TabAccent::for_ramp(&KitTokens::get(), AccentRamp::Main)
}

/// Close each ribbon list (view state).
pub(super) fn close_doors(state: &mut State) {
    state.ribbon_more = None;
    state.ribbon_view.mode_open = false;
}

/// The button and its list at the left of the ribbon card `card`. Returns
/// where the groups start: the card's left edge when the preference is off.
pub(super) fn mode(ui: &mut Ui, state: &mut State, pal: &Tokens, card: Rect) -> f32 {
    let Some(r) = mode_button(ui, state, pal, card) else { return card.left() };
    mode_list(ui, state, pal, r);
    let x = r.right() + kit::CARD_INSET + pal.ribbon_tab_gap;
    if !state.ribbon_view.folded {
        let line = [Pos2::new(x, card.top() + 4.0), Pos2::new(x, card.bottom() - 3.0)];
        ui.painter().line_segment(line, KitTokens::get().tertiary_border(pal.border));
    }
    x + kit::PANEL_GAP
}

/// The machine-mode button: the mode's name and a down mark. A click opens
/// the list of modes (`mode_list`). Since slice 43c (D32) a preference,
/// off by default (`mode_pref`): `None` when it is off.
fn mode_button(ui: &mut Ui, state: &mut State, pal: &Tokens, card: Rect) -> Option<Rect> {
    // #4487: the machine's identity, not the work kind - a part-in-spindle
    // mill stays captioned as its mill.
    let caption = super::mode_pref::caption(state)?;
    let galley = ui
        .painter()
        .layout_no_wrap(caption.to_owned(), egui::FontId::proportional(pal.font_label), pal.text);
    let text_w = galley.size().x;
    let text_h = galley.size().y;
    let mark = pal.font_label * 0.6;
    let pad = pal.ribbon_tab_pad_x * 0.5;
    let inset = kit::CARD_INSET;
    let h = BUTTON_H.min(card.height() - 2.0 * inset).max(0.0);
    let r = Rect::from_min_size(
        Pos2::new(card.left() + inset, card.center().y - h * 0.5),
        Vec2::new(text_w + mark + 3.0 * pad, h),
    );
    let resp = ui.interact(r, ui.scope_id().with("ribbon-mode"), Sense::click());
    let open = state.ribbon_view.mode_open;
    let p = ui.painter();
    if open || resp.is_pointer_button_down_on() {
        p.rect_filled(r, pal.radius_widget, pal.selection_bg);
    } else if resp.hovered() {
        p.rect_filled(r, pal.radius_widget, pal.field_hover);
    }
    let text_x = r.left() + pad;
    p.galley(Pos2::new(text_x, r.center().y - text_h * 0.5), galley, pal.text);
    let mx = text_x + text_w + pad + mark * 0.5;
    let my = r.center().y;
    p.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(mx - mark * 0.5, my - mark * 0.25),
            Pos2::new(mx + mark * 0.5, my - mark * 0.25),
            Pos2::new(mx, my + mark * 0.35),
        ],
        pal.text_dim,
        egui::Stroke::NONE,
    ));
    let name = format!("{MODE_NAME}: {caption}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let clicked = resp.clicked();
    resp.on_hover_text(format!("{caption} workspace - pick the machine mode (undoable)"));
    if clicked {
        close_doors(state);
        state.ribbon_view.mode_open = !open;
    }
    Some(r)
}

/// The machine-mode list under its button: one row per mode in
/// `machine_modes::MACHINE_MODES`. A row switches the workspace through
/// the undoable `LoadBuiltinMachine` command; a press outside closes it.
fn mode_list(ui: &mut Ui, state: &mut State, pal: &Tokens, button: Rect) {
    if !state.ribbon_view.mode_open {
        let base = ui.scope_id().with("ribbon-mode-list");
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        return;
    }
    let g = pal.dropdown();
    let row_h = pal.row_height;
    let current = camcraft_app::machine::kind_of(&state.world);
    let panel = Rect::from_min_size(
        Pos2::new(button.left(), button.bottom() + g.gap),
        Vec2::new(g.menu_width, row_h * machine_modes::MACHINE_MODES.len() as f32),
    );
    let base = ui.scope_id().with("ribbon-mode-list");
    let button_id = ui.scope_id().with("ribbon-mode");
    // Escape closes the list and gives the focus back to its button.
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        ui.memory_mut(|m| m.request_focus(button_id));
        return;
    }
    // The focus starts on the row of the current mode (once per opening).
    // The area draws no row in its first frame, so the request repeats
    // until a row holds the focus.
    let started = ui.data_mut(|d| d.get_temp::<bool>(base)).unwrap_or(false);
    if !started {
        let at = machine_modes::MACHINE_MODES.iter().position(|(k, _, _)| *k == current).unwrap_or(0);
        ui.memory_mut(|m| m.request_focus(base.with(at)));
    }
    let rows = machine_modes::MACHINE_MODES.len();
    let mut picked = None;
    egui::Area::new(base)
        .fixed_pos(panel.min)
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            let p = ui.painter();
            p.rect_filled(panel, pal.radius_menu, pal.ink);
            p.rect_stroke(panel, pal.radius_menu, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Outside);
            for (k, (kind, caption, machine)) in machine_modes::MACHINE_MODES.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(panel.left(), panel.top() + k as f32 * row_h),
                    Vec2::new(panel.width(), row_h),
                );
                let resp = ui.interact(r, base.with(k), Sense::click());
                let active = *kind == current;
                if resp.has_focus() {
                    ui.data_mut(|d| d.insert_temp(base, true));
                    // Up and Down move through the rows.
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(resp.id, egui::EventFilter { vertical_arrows: true, ..Default::default() });
                    });
                    let step = ui.input_mut(|inp| {
                        if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                            1_isize
                        } else if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                            -1
                        } else {
                            0
                        }
                    });
                    let to = if step > 0 { (k + 1).min(rows - 1) } else if step < 0 { k.saturating_sub(1) } else { k };
                    if to != k {
                        ui.memory_mut(|m| m.request_focus(base.with(to)));
                    }
                    p.rect_stroke(r, 0.0, egui::Stroke::new(1.0, pal.text_dim), egui::StrokeKind::Inside);
                }
                if resp.hovered() {
                    p.rect_filled(r, 0.0, pal.field_hover);
                } else if active {
                    p.rect_filled(r, 0.0, pal.selection_bg);
                }
                painted::menu_item(&resp, caption, true, Some(active));
                p.text(
                    r.left_center() + Vec2::new(g.pad_x, 0.0),
                    egui::Align2::LEFT_CENTER,
                    *caption,
                    egui::FontId::proportional(pal.font_row),
                    pal.text,
                );
                let clicked = resp.clicked();
                resp.on_hover_text(format!("{caption} workspace - mounts {machine} (undoable)"));
                if clicked {
                    picked = Some(*kind);
                }
            }
        });
    if let Some(kind) = picked {
        machine_modes::set_machine_mode(state, kind);
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
        return;
    }
    let outside = ui.input(|i| {
        i.pointer.button_pressed(egui::PointerButton::Primary)
            && i.pointer
                .interact_pos()
                .is_none_or(|p| !button.contains(p) && !panel.contains(p))
    });
    if outside {
        state.ribbon_view.mode_open = false;
        ui.data_mut(|d| d.remove_temp::<bool>(base));
    }
}
