//! The ribbon's tab row (#5500, UI revD slice 7b): the machine-mode button
//! with its list, then the workflow tabs in the form of the SolidCraft
//! kit's `ribbon::tabs`; our own design notes and the revD mockups of 2026-11-29.

use egui::{Pos2, Rect, Sense, Ui, Vec2};
use solidcraft_theme::{AccentRamp, TabAccent, Tokens as KitTokens};
use solidcraft_ui_kit::ribbon as kit;

use crate::machine_modes;
use crate::ribbon_tabs::{WorkTab, tabs_for};
use crate::state::State;

use crate::egui_app::painted;
use crate::egui_app::theme::Tokens;

/// The AccessKit name prefix of the machine-mode button.
pub(in crate::egui_app) const MODE_NAME: &str = "Machine mode";

/// The accent of a workflow tab: the theme's main accent, and the
/// success ramp for Simulate (revD-7), from the kit tokens only. The ink
/// falls back to the text ink where it would not read on the tint.
pub(in crate::egui_app) fn accent_of(tab: WorkTab, t: &KitTokens) -> TabAccent {
    if tab != WorkTab::Simulate {
        return TabAccent::for_ramp(t, AccentRamp::Main);
    }
    let soft = t.form_success_fill;
    let ink = if solidcraft_theme::contrast_ratio(t.form_success, soft) >= 4.5 { t.form_success } else { t.text };
    TabAccent { color: t.form_success, ink, soft }
}

/// Close each ribbon dropdown (view state).
pub(in crate::egui_app) fn close_doors(state: &mut State) {
    state.ribbon_more = None;
    state.ribbon_view.tabs_open = false;
    state.ribbon_view_open = false;
    state.ribbon_theme_open = false;
    state.ribbon_recent_open = None;
}

/// Select `tab`: view state only. A door of another tab closes, so that
/// no dropdown hangs under a button that is gone.
pub(in crate::egui_app) fn select(state: &mut State, tab: WorkTab) {
    if state.ribbon_view.tab == Some(tab) {
        return;
    }
    state.ribbon_view.tab = Some(tab);
    close_doors(state);
}

/// The tab row in `band`: the mode button at the left, the workflow tabs
/// after it. Each tab is drawn in the kit ribbon's form: its width is the
/// label in the kit's button face plus 24, its rect the kit's tab row less
/// `CARD_INSET`, its colours `ribbon::tab_style` (the selected tab is the
/// soft accent pill). CamCraft draws the row itself so that each tab is an
/// AccessKit `Tab` with its selected state: the kit's tabs are plain
/// buttons, and the Simulate and Post tabs share their words with ribbon
/// cells. Returns the right end of the tabs, where the update notice may
/// start. The tabs and their "»" door stop at `right`, left of the
/// search field and Fold (#5499).
pub(super) fn tab_row(ui: &mut Ui, state: &mut State, pal: &Tokens, band: Rect, right: f32) -> f32 {
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    let mode = mode_button(ui, state, pal, band);
    let tabs = tabs_for(machine);
    let active = state.ribbon_view.active(machine);
    let kt = KitTokens::get();
    // The kit's semibold face where its weight families are installed (a
    // bare test context has none): never a panic, the plain face instead.
    let plain = egui::FontId::proportional(kt.font_button);
    let kit_face = solidcraft_ui_kit::type_face::semibold(kt.font_button);
    let face = if ui.ctx().fonts(|f| f.families().contains(&kit_face.family)) { kit_face } else { plain.clone() };
    let inset = kit::CARD_INSET;
    let corner = kt.radius_lg.saturating_sub(inset as u8).max(kt.radius_sm / 2);
    let start = mode.right() + pal.ribbon_tab_gap;
    let widths: Vec<f32> = tabs
        .iter()
        .map(|tab| ui.painter().layout_no_wrap(tab.label().to_owned(), face.clone(), kt.text).size().x + 24.0)
        .collect();
    let shown = tabs_that_fit(&widths, start, right);
    let top = band.top() + inset;
    let h = (band.height() - 2.0 * inset).max(0.0);
    let scope = ui.scope_id();
    let id_of = |tab: &WorkTab| scope.with(("ribbon-work-tab", tab.id()));
    let overflow_id = scope.with("ribbon-tabs-overflow");
    let mut x = start;
    let mut picked = None;
    for (i, tab) in tabs.iter().take(shown).enumerate() {
        let r = Rect::from_min_size(Pos2::new(x, top), Vec2::new(widths[i], h));
        let selected = *tab == active;
        let resp = ui.interact(r, id_of(tab), Sense::click());
        let style = kit::tab_style(&kt, accent_of(*tab, &kt), false, selected, resp.hovered());
        ui.painter().rect(r, corner, style.fill, egui::Stroke::new(1.0, style.outline), egui::StrokeKind::Inside);
        let font = if selected { face.clone() } else { plain.clone() };
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tab.label(), font, style.ink);
        let label = tab.label();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
        ui.ctx().accesskit_node_builder(resp.id, |b| {
            b.set_role(egui::accesskit::Role::Tab);
            b.set_selected(selected);
        });
        if resp.has_focus() {
            // Left and Right move between the tabs, not by screen position.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() });
            });
            let step = ui.input_mut(|inp| {
                if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                    1_isize
                } else if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                    -1
                } else {
                    0
                }
            });
            if step < 0 && i > 0 {
                ui.memory_mut(|m| m.request_focus(id_of(&tabs[i - 1])));
                picked = Some(tabs[i - 1]);
            } else if step > 0 && i + 1 < shown {
                ui.memory_mut(|m| m.request_focus(id_of(&tabs[i + 1])));
                picked = Some(tabs[i + 1]);
            } else if step > 0 && shown < tabs.len() {
                ui.memory_mut(|m| m.request_focus(overflow_id));
            }
        }
        let clicked = resp.clicked();
        if clicked {
            // A click leaves the focus on the tab, so that the arrow keys go on from it.
            resp.request_focus();
        }
        resp.on_hover_text(tip_of_tab(*tab));
        if clicked {
            picked = Some(*tab);
        }
        x = r.right() + 2.0;
    }
    let hidden = &tabs[shown..];
    if !hidden.is_empty() {
        let r = Rect::from_min_size(Pos2::new(x, top), Vec2::new(OVERFLOW_W, h));
        overflow_button(ui, state, &kt, &face, r, overflow_id, hidden.contains(&active), corner);
        x = r.right() + 2.0;
        if let Some(tab) = tabs_overflow_list(ui, state, pal, r, hidden, active, overflow_id) {
            picked = Some(tab);
        }
    }
    if let Some(tab) = picked {
        select(state, tab);
    }
    mode_list(ui, state, pal, mode);
    x
}

/// A workflow tab or the "»" door has the keyboard focus (a click leaves
/// the focus on the tab so that the arrow keys go on from it). The focus
/// is on a button, not in a text field (#5499: `S` still opens the
/// search then).
pub(super) fn tab_has_focus(ui: &Ui, state: &State) -> bool {
    let Some(focused) = ui.memory(|m| m.focused()) else {
        return false;
    };
    let scope = ui.scope_id();
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    focused == scope.with("ribbon-tabs-overflow")
        || tabs_for(machine).iter().any(|t| focused == scope.with(("ribbon-work-tab", t.id())))
}

/// The width of the "»" door at the end of the tab row.
const OVERFLOW_W: f32 = 30.0;

/// How many of the tabs (their `widths`, two points apart) fit between
/// `start` and `right`. When not all fit, the room of the "»" door is
/// kept free, so that the tabs left out stay reachable.
fn tabs_that_fit(widths: &[f32], start: f32, right: f32) -> usize {
    let end_after = |n: usize| start + widths.iter().take(n).map(|w| w + 2.0).sum::<f32>();
    if end_after(widths.len()) <= right {
        return widths.len();
    }
    (0..widths.len()).rev().find(|&n| end_after(n) + OVERFLOW_W <= right).unwrap_or(0)
}

/// The "»" button: it opens the list of the tabs that do not fit. It is
/// drawn as the selected pill while the active tab is in that list.
#[allow(clippy::too_many_arguments)]
fn overflow_button(
    ui: &mut Ui,
    state: &mut State,
    kt: &KitTokens,
    face: &egui::FontId,
    r: Rect,
    id: egui::Id,
    holds_active: bool,
    corner: u8,
) {
    let resp = ui.interact(r, id, Sense::click());
    let open = state.ribbon_view.tabs_open;
    let style = kit::tab_style(kt, TabAccent::for_ramp(kt, AccentRamp::Main), false, holds_active || open, resp.hovered());
    ui.painter().rect(r, corner, style.fill, egui::Stroke::new(1.0, style.outline), egui::StrokeKind::Inside);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "\u{bb}", face.clone(), style.ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, OVERFLOW_NAME));
    let clicked = resp.clicked();
    resp.on_hover_text("More tabs: the tabs that do not fit this window");
    if clicked {
        close_doors(state);
        state.ribbon_view.mode_open = false;
        state.ribbon_view.tabs_open = !open;
    }
}

/// The AccessKit name of the "»" button of the tab row.
pub(in crate::egui_app) const OVERFLOW_NAME: &str = "More tabs";

/// The list under the "»" button: one row for each tab that does not fit.
/// A row is the act of the tab itself. Escape and a press outside close it.
/// Returns the tab that a row picked.
fn tabs_overflow_list(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    button: Rect,
    hidden: &[WorkTab],
    active: WorkTab,
    button_id: egui::Id,
) -> Option<WorkTab> {
    if !state.ribbon_view.tabs_open {
        return None;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        state.ribbon_view.tabs_open = false;
        ui.memory_mut(|m| m.request_focus(button_id));
        return None;
    }
    let g = pal.dropdown();
    let panel = Rect::from_min_size(
        Pos2::new(button.right() - g.menu_width, button.bottom() + g.gap),
        Vec2::new(g.menu_width, pal.row_height * hidden.len() as f32),
    );
    let base = ui.scope_id().with("ribbon-tabs-list");
    let mut picked = None;
    egui::Area::new(base).fixed_pos(panel.min).order(egui::Order::Foreground).movable(false).show(ui.ctx(), |ui| {
        let p = ui.painter();
        p.rect_filled(panel, pal.radius_menu, pal.ink);
        p.rect_stroke(panel, pal.radius_menu, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Outside);
        for (k, tab) in hidden.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(panel.left(), panel.top() + k as f32 * pal.row_height),
                Vec2::new(panel.width(), pal.row_height),
            );
            let resp = ui.interact(r, base.with(k), Sense::click());
            if resp.hovered() {
                p.rect_filled(r, 0.0, pal.field_hover);
            } else if *tab == active {
                p.rect_filled(r, 0.0, pal.selection_bg);
            }
            painted::menu_item(&resp, tab.label(), true, Some(*tab == active));
            p.text(
                r.left_center() + Vec2::new(g.pad_x, 0.0),
                egui::Align2::LEFT_CENTER,
                tab.label(),
                egui::FontId::proportional(pal.font_row),
                pal.text,
            );
            let clicked = resp.clicked();
            resp.on_hover_text(tip_of_tab(*tab));
            if clicked {
                picked = Some(*tab);
            }
        }
    });
    if picked.is_none() {
        let outside = ui.input(|i| {
            i.pointer.button_pressed(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_none_or(|p| !button.contains(p) && !panel.contains(p))
        });
        if outside {
            state.ribbon_view.tabs_open = false;
        }
    }
    picked
}

/// The hover text of a workflow tab.
fn tip_of_tab(tab: WorkTab) -> String {
    match tab {
        WorkTab::Setup => "Setup: the document, the setup, the tools and the view".to_owned(),
        WorkTab::Ops(s) => format!("{}: create operations, generate, inspect and post", s.label()),
        WorkTab::Simulate => "Simulate: play the program, check the stock".to_owned(),
        WorkTab::Post => "Post: write the NC program".to_owned(),
    }
}

/// The machine-mode button: the mode's name and a down mark. A click
/// opens the list of modes (`mode_list`). The machine-mode card of revD is
/// #5501; this button keeps the switch one click away until then.
fn mode_button(ui: &mut Ui, state: &mut State, pal: &Tokens, band: Rect) -> Rect {
    // #4487: the machine's identity, not the work kind - a part-in-spindle
    // mill stays captioned as its mill.
    let current = camcraft_app::machine::kind_of(&state.world);
    let caption = machine_modes::MACHINE_MODES
        .iter()
        .find(|(k, _, _)| *k == current)
        .map_or("Machine", |(_, c, _)| *c);
    let galley = ui
        .painter()
        .layout_no_wrap(caption.to_owned(), egui::FontId::proportional(pal.font_label), pal.text);
    let text_w = galley.size().x;
    let text_h = galley.size().y;
    let mark = pal.font_label * 0.6;
    let pad = pal.ribbon_tab_pad_x * 0.5;
    let inset = kit::CARD_INSET;
    let r = Rect::from_min_size(
        Pos2::new(band.left() + inset, band.top() + inset),
        Vec2::new(text_w + mark + 3.0 * pad, (band.height() - 2.0 * inset).max(0.0)),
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
    r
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
