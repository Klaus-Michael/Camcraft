//! The menus of the ribbon row and what its buttons do: the menu of a group
//! under its caption or its "More" button, the menu half of Generate, the
//! rows of the » menu, and the kit row's actions mapped to our commands.
//! One menu is open at a time; which one is view state.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no HSMWorks material.

use egui::{Rect, Ui};
use solidcraft_ui_kit::ribbon as kit;

use camcraft_app::operation;

use crate::state::State;

use crate::egui_app::theme::Tokens;

use super::cmd::{Cmd, Group};
use super::gates::{enabled, follow_gate};
use super::menu_rows::{Rows, cmd_item};
use super::ribbon_ids::{cmd_of, id_of};
use super::ribbon_row::{KIT_HANDLES, RowDrawn};
use super::run::{run_cmd, toggle_pin};
use super::section_drop::{drop_of, row_text, section_drop};

/// Which group menu is open: a family's (the document door state,
/// `State::ribbon_more`) or a fixed group's, by its title (view state in
/// egui's memory, `open_fixed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum MenuKey {
    Section(operation::Section),
    Fixed(&'static str),
}

/// The fixed group whose menu is open (view state; one at a time).
pub(in crate::egui_app) fn open_fixed(ui: &Ui, base: egui::Id) -> Option<&'static str> {
    ui.data(|d| d.get_temp::<&'static str>(base.with("fixed-menu")))
}

pub(in crate::egui_app) fn set_open_fixed(ui: &Ui, base: egui::Id, title: Option<&'static str>) {
    ui.data_mut(|d| {
        if let Some(t) = title {
            d.insert_temp(base.with("fixed-menu"), t);
        } else {
            d.remove::<&'static str>(base.with("fixed-menu"));
        }
    });
}

/// Whether the open family menu was opened by its "More" button: it then
/// hangs under that button, not under the caption (view state).
pub(super) fn opened_at_more(ui: &Ui, base: egui::Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(base.with("menu-at-more"))).unwrap_or(false)
}

/// The egui memory key of the open group menu's rows (tests read it).
#[cfg(test)]
pub(in crate::egui_app) const DROP_KEY: &str = "camcraft.ribbon.drop";

/// The menu that is open now, if one is.
pub(super) fn open_menu(ui: &Ui, state: &State, base: egui::Id) -> Option<MenuKey> {
    state.ribbon_more.map(MenuKey::Section).or_else(|| open_fixed(ui, base).map(MenuKey::Fixed))
}

/// The open group menu (#5889: every group's label opens all its
/// commands). Self-heal first: a menu whose group left the row (another
/// machine, the » menu) closes itself.
pub(super) fn group_menus(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    base: egui::Id,
    drawn: &RowDrawn,
    panel: Rect,
    was_open: Option<MenuKey>,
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
    let Some(key) = open_menu(ui, state, base) else {
        return;
    };
    let Some(drop) = drawn.group_of(key).and_then(|g| drop_of(g, panel, pal, opened_at_more(ui, base))) else {
        return;
    };
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(DROP_KEY), drop.rows.clone()));
    if section_drop(ui, state, pal, base, &drop, was_open == Some(key)) {
        match key {
            MenuKey::Section(s) if state.ribbon_more == Some(s) => state.ribbon_more = None,
            MenuKey::Section(_) => {}
            MenuKey::Fixed(_) => set_open_fixed(ui, base, None),
        }
    }
}

/// A row of the » menu.
pub(super) fn overflow_item(c: Cmd, state: &State) -> solidcraft_ui_kit::Item {
    let id = id_of(c);
    let mut item = solidcraft_ui_kit::Item::action(&id, &row_text(c, state), "");
    item.enabled = enabled(c, state);
    item.aliases.push(format!("{}{id}", KIT_HANDLES.more_row));
    item.params = Some(serde_json::json!({"ribbon_fallback": true}));
    item
}

/// The menu under the Generate button's lower half (flow v1 2.2): the kit's
/// menu popup with the rows and the refusals of the Operations menu.
pub(super) fn generate_menu(ui: &Ui, state: &mut State, half: &egui::Response) {
    if !half.clicked() && !solidcraft_ui_kit::Menu::response_is_open(half) {
        return;
    }
    let mut rows = Rows::default();
    let items: Vec<_> = super::row_plan::GENERATE_MENU.iter().map(|c| cmd_item(&mut rows, state, *c, None)).collect();
    let out = solidcraft_ui_kit::Menu::button_items_output(half, &items);
    rows.run(ui, state, &out);
}

/// Open or close the menu of the group `key`. `at_more`: from the family's
/// "More" button.
pub(super) fn toggle_menu(ui: &Ui, state: &mut State, base: egui::Id, key: MenuKey, at_more: bool) {
    ui.data_mut(|d| d.insert_temp(base.with("menu-at-more"), at_more));
    match key {
        MenuKey::Section(s) => {
            set_open_fixed(ui, base, None);
            run_cmd(Cmd::More(s), state);
        }
        MenuKey::Fixed(t) => {
            let open = open_fixed(ui, base) == Some(t);
            set_open_fixed(ui, base, (!open).then_some(t));
            state.ribbon_more = None;
        }
    }
}

/// Run what the row reports: a command, a pin, a group menu.
pub(super) fn act(ui: &Ui, state: &mut State, base: egui::Id, plan: &[Group], drawn: &RowDrawn, actions: Vec<kit::Action>) {
    for a in actions {
        match a {
            kit::Action::Run { id, .. } => match cmd_of(plan, &id) {
                Some(Cmd::More(s)) => toggle_menu(ui, state, base, MenuKey::Section(s), true),
                Some(c) if enabled(c, state) => {
                    set_open_fixed(ui, base, None);
                    state.ribbon_more = None;
                    run_cmd(c, state);
                }
                Some(c) => follow_gate(c, state),
                None => diag_warn!("ribbon: no command has the id {id}"),
            },
            // The pin gesture lives at the button (M6.2): a right-click.
            kit::Action::Menu { id, .. } => {
                if let Some(Cmd::Create(i)) = cmd_of(plan, &id) {
                    toggle_pin(state, i);
                }
            }
            kit::Action::Section { group } | kit::Action::Open { group } => match drawn.groups.get(group).map(|g| g.key) {
                Some(key) => toggle_menu(ui, state, base, key, false),
                None => diag_warn!("ribbon: the kit named group {group}, which the plan does not hold"),
            },
            // Pins stay a document command with the right-click (#5889 Q8).
            kit::Action::Drop { .. } => {}
        }
    }
}
