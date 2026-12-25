//! The folded ribbon (#5499, flow slice 21): the names of the groups in one
//! low row, so that the view gains the room of the buttons. Each name opens
//! the menu of its group, as its caption does on the open ribbon, and
//! "Open ribbon" at the right brings the buttons back. View > Panels >
//! Ribbon folds and opens it too.
//! Provenance: our own design notes; the look is the SolidCraft kit's
//! `ribbon::tab_style`.

use egui::{Rect, Sense, Ui, Vec2};
use solidcraft_ui_kit::ribbon as kit;

use crate::state::State;

use super::ribbon_menus::{open_menu, toggle_menu};
use super::ribbon_row::{GroupDrawn, RowDrawn, group_name, key_of};
use super::row_plan::{RowFacts, left_groups, run_group};

/// The AccessKit name of the button that opens a folded ribbon.
pub(in crate::egui_app) const OPEN_NAME: &str = "Open ribbon";

/// Draw the names of the groups in `rect`.
pub(super) fn row(ui: &mut Ui, state: &mut State, base: egui::Id, rect: Rect, facts: &RowFacts) -> RowDrawn {
    let mut drawn = RowDrawn::default();
    let open_w = width(ui, OPEN_NAME, false);
    let open_at = Rect::from_min_max(egui::pos2(rect.right() - open_w - kit::CARD_INSET, rect.top()), rect.max);
    let mut x = rect.left();
    let mut plan = left_groups(facts, &[]);
    plan.push(run_group());
    let open = open_menu(ui, state, base);
    for g in &plan {
        let key = key_of(g);
        let w = width(ui, g.title, true);
        let fits = x + w <= open_at.left();
        let at = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w, rect.height()));
        if fits {
            let name = group_name(g.title);
            if button(ui, base.with(("fold", g.title)), at, (g.title, &name), Some(open == Some(key))).clicked() {
                toggle_menu(ui, state, base, key, false);
            }
            x = at.right();
        } else {
            drawn.more = true;
        }
        let at = fits.then_some(at);
        drawn.groups.push(GroupDrawn { title: g.title, key, cmds: g.menu.clone(), rect: at, label: at, more: None, rest: Vec::new(), shown: 0 });
    }
    let resp = button(ui, base.with("fold-open"), open_at, (OPEN_NAME, OPEN_NAME), None);
    if resp.on_hover_text("Show the buttons of the ribbon again").clicked() {
        super::mode_button::close_doors(state);
        state.set_ribbon_folded(false);
    }
    drawn
}

/// The room of one name: the kit's tab width, with its arrow for a menu.
fn width(ui: &Ui, text: &str, arrow: bool) -> f32 {
    let kt = solidcraft_theme::Tokens::get();
    let w = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(kt.font_button), kt.text).size().x;
    w + 24.0 + if arrow { 12.0 } else { 0.0 }
}

/// One button of the folded row, in the look of a kit ribbon tab; `menu` is
/// whether its menu is open, `None` for a button without one.
fn button(ui: &Ui, id: egui::Id, at: Rect, (text, name): (&str, &str), menu: Option<bool>) -> egui::Response {
    let kt = solidcraft_theme::Tokens::get();
    let inset = kit::CARD_INSET;
    let r = at.shrink2(Vec2::new(1.0, inset));
    let resp = ui.interact(r, id, Sense::click());
    let style = kit::tab_style(&kt, super::mode_button::accent(), false, menu == Some(true), resp.hovered());
    let p = ui.painter();
    p.rect(r, kt.radius_sm, style.fill, egui::Stroke::new(1.0, style.outline), egui::StrokeKind::Inside);
    let dx = if menu.is_some() { -6.0 } else { 0.0 };
    let word = p.text(r.center() + Vec2::new(dx, 0.0), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(kt.font_button), style.ink);
    if menu.is_some() {
        kit::dropdown_arrow(p, egui::pos2(word.right() + 8.0, r.center().y), style.ink);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp
}
