//! The command search (#5499, UI revD slice 7a): the "Search commands" field
//! of the application bar (flow slice 26) with its result list. The field and the rows are the SolidCraft kit's
//! `CommandSearch` and `MenuItem::search_row`; the command list is
//! `ribbon_search`'s. Provenance: our own design notes and the revD
//! mockups of 2026-11-29; no HSMWorks material involved.

use egui::{Event, Key, Pos2, Rect, Sense, Ui, UiBuilder, Vec2};
use solidcraft_theme::Tokens as KitTokens;
use solidcraft_ui_kit::{CommandSearch, Icon, Menu, MenuItem, SearchFieldGeometry};

use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::Tokens;

use super::gates::icon_of;
use super::ribbon_search::{self, Hit};

/// The AccessKit name of the search field.
pub(in crate::egui_app) const SEARCH_NAME: &str = "Search commands";
/// The key that puts the focus in the search field.
pub(in crate::egui_app) const SEARCH_KEY: &str = "S";

/// The key `S` with no text field focused opens the search: the focus
/// goes into the field. The key's text event is dropped, so that the
/// letter does not land in the field. A key with the command or alt
/// modifier is a shortcut of the table and stays.
pub(in crate::egui_app) fn take_key(ui: &mut Ui, state: &mut State) {
    if state.ribbon_view.search_open {
        return;
    }
    if ui.memory(|m| m.focused().is_some()) {
        return;
    }
    let pressed = ui.input(|i| i.key_pressed(Key::S) && !i.modifiers.command && !i.modifiers.alt);
    if !pressed {
        return;
    }
    ui.input_mut(|i| {
        i.events.retain(|e| !matches!(e, Event::Key { key: Key::S, .. }));
        i.events.retain(|e| !matches!(e, Event::Text(t) if t.eq_ignore_ascii_case("s")));
    });
    state.ribbon_view.open_search();
}

/// The search field in `field` and, while it holds text, its result list.
pub(super) fn search_field(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>, field: Rect) {
    let view = &mut state.ribbon_view;
    // Esc clears the field and closes it.
    if view.search_open && ui.input(|i| i.key_pressed(Key::Escape)) {
        view.close_search();
    }
    let open = view.search_open;
    let focus = std::mem::take(&mut view.search_focus);
    let h = field.height();
    let mut query = std::mem::take(&mut view.search);
    let before = query.clone();
    let geometry = SearchFieldGeometry {
        height: h,
        radius: CommandSearch::field_radius(if open { 1.0 } else { 0.0 }, true),
        progress: if open { 1.0 } else { 0.0 },
    };
    let resp = ui
        .scope_builder(UiBuilder::new().max_rect(field), |ui| {
            CommandSearch::field(ui, &mut query, false, focus, open, geometry, Some(SEARCH_KEY), 80)
        })
        .inner;
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(SEARCH_NAME));
    // A closed field is not editable: a click on it opens it.
    if !open {
        let click = ui.interact(field, ui.scope_id().with("ribbon-search-open"), Sense::click());
        if click.clicked() {
            state.ribbon_view.open_search();
        }
        state.ribbon_view.search = query;
        return;
    }
    if query != before {
        state.ribbon_view.search_sel = 0;
    }
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    let (down, up) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp)));
    let found = ribbon_search::hits(state, &query);
    let last = found.len().saturating_sub(1);
    let sel = &mut state.ribbon_view.search_sel;
    *sel = (*sel).min(last);
    if down {
        *sel = (*sel + 1).min(last);
    }
    if up {
        *sel = sel.saturating_sub(1);
    }
    let sel = *sel;
    let mut picked: Option<Hit> = None;
    if enter && (resp.has_focus() || resp.lost_focus()) {
        picked = found.get(sel).cloned();
    }
    let mut over_list = false;
    if !query.trim().is_empty() {
        let (clicked, rect) = results(ui, pal, icons, field, &query, &found, sel);
        over_list = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));
        if let Some(hit) = clicked {
            picked = Some(hit);
        }
    }
    state.ribbon_view.search = query;
    if let Some(hit) = picked {
        ribbon_search::run(state, &hit);
        if let Some(f) = hit.field {
            super::op_field_search::request(ui.ctx(), f);
        }
        state.ribbon_view.close_search();
        return;
    }
    // Focus that leaves the field closes it, unless it went to the list.
    if !focus && !resp.has_focus() && !over_list {
        state.ribbon_view.close_search();
    }
}

/// The result list under the field: the kit's menu card with the kit's
/// search rows (each wears its button's glyph) and a line of keys. Returns
/// the row that was clicked and the list's rect.
fn results(
    ui: &mut Ui,
    pal: &Tokens,
    icons: Option<&IconSet>,
    field: Rect,
    query: &str,
    found: &[Hit],
    sel: usize,
) -> (Option<Hit>, Rect) {
    let kt = KitTokens::get();
    let width = CommandSearch::width().max(field.width());
    let pos = Pos2::new((field.right() - width).max(ui.max_rect().left()), field.bottom() + 4.0);
    let mut clicked = None;
    let base = ui.scope_id().with("ribbon-search-results");
    let area = egui::Area::new(base)
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            Menu::frame().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if found.is_empty() {
                    ui.label(egui::RichText::new("No command found").color(kt.form_dim));
                }
                for (k, hit) in found.iter().enumerate() {
                    let id = format!("ribbon-search-{k}");
                    let glyph = icon_of(hit.cmd);
                    let ink = pal.text;
                    let paint = move |p: &egui::Painter, r: Rect, opacity: f32| {
                        let tint = ink.gamma_multiply(opacity);
                        if let Some(tex) = icons.and_then(|s| glyph.and_then(|g| s.texture(g))) {
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            p.image(tex.id(), Rect::from_center_size(r.center(), Vec2::splat(r.width())), uv, tint);
                        }
                    };
                    let mut item = MenuItem::new(&id, &hit.name, Icon::Paint(&paint));
                    item.shortcut = &hit.key;
                    item.enabled = hit.live;
                    item.highlighted = k == sel;
                    // A disabled row says why where a live one names its place.
                    let path = hit.why.as_deref().unwrap_or(&hit.path);
                    let resp = item.search_row(ui, query, path, None);
                    let tip = hit.why.clone().unwrap_or_else(|| hit.path.clone());
                    ui.ctx().accesskit_node_builder(resp.id, |b| {
                        b.set_description(tip.as_str());
                        if !hit.live {
                            b.set_disabled();
                        }
                    });
                    if resp.clicked() {
                        clicked = Some(hit.clone());
                    }
                }
                ui.add_space(kt.space_4);
                ui.label(egui::RichText::new("Up and Down select, Enter runs, Esc closes").color(kt.form_dim).size(kt.font_small));
            });
        });
    (clicked, area.response.rect)
}
