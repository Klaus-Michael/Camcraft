//! The app bar menus as SolidCraft kit items (#5959): each menu of the
//! command table becomes a `Vec<Item>` for the kit's menu popup, and each
//! row records what it runs. A pick runs the same path as the row it
//! replaces: `run_cmd` for a table command (the keyboard's path into
//! `crate::actions`), the layout requests, the theme
//! commands, the recent files, and the Help rows' windows and link.
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use camcraft_app::machine::Kind;
use camcraft_app::operation;
use egui::Ui;
use solidcraft_ui_kit::{Item, MenuOutput};

use crate::egui_app::recent_drop::{self, RecentRow};
use crate::state::{CommandKind, LayoutRequest, State};

use super::cmd::{Cmd, text_of, tip_of};
use super::gates::{disabled_reason, enabled};
use super::run::run_cmd;
use super::table::{self, Menu};
use super::view_menus;

/// What a picked row does.
pub(in crate::egui_app) enum Act {
    /// A table command, through `run_cmd`.
    Run(Cmd),
    /// A View > Panels row: its layout request.
    Layout(LayoutRequest),
    /// View > Panels > Panel setups….
    PanelSetups,
    /// View > Panels > Ribbon: fold the ribbon or open it.
    FoldRibbon,
    /// File > Open recent or Import recent: a recent file, or Clear recent.
    Recent(camcraft_app::recent::RecentKind, RecentRow),
    /// File > Open example: an installed example project.
    Example(std::path::PathBuf),
    /// Help > About CamCraft: the About page of the Settings window.
    About,
    /// A command of View > Theme.
    Queue(Box<CommandKind>),
    /// A row that shows the state in force: a pick changes nothing.
    Nothing,
    /// Help > Tips.
    Tips,
    /// Help > Keyboard shortcuts.
    Shortcuts,
    /// Help > User guide (a browser tab).
    Guide,
    /// View > Theme > More themes…: the Settings window's full list (#5964).
    MoreThemes,
}

/// The id prefixes of the rows and of the submenus.
const ROW_ID: &str = "camcraft-menu-row:";
const BRANCH_ID: &str = "camcraft-menu-branch:";

/// The rows of one open menu: what each kit item runs, and the AccessKit
/// names that differ from a row's text. Built each frame in the same order,
/// so the ids stay the same while the menu is open.
#[derive(Default)]
pub(in crate::egui_app) struct Rows {
    acts: Vec<Act>,
    branches: usize,
    names: Vec<(String, &'static str)>,
}

impl Rows {
    /// A row that runs `act`.
    pub(in crate::egui_app) fn item(&mut self, label: &str, act: Act) -> Item {
        let id = format!("{ROW_ID}{}", self.acts.len());
        self.acts.push(act);
        Item::action(&id, label, "")
    }

    /// A submenu row: `label` opens `children`.
    pub(in crate::egui_app) fn submenu(&mut self, label: &str, children: Vec<Item>) -> Item {
        let id = format!("{BRANCH_ID}{}", self.branches);
        self.branches += 1;
        Item::submenu(&id, label, "", children)
    }

    /// The menu was drawn (`out`): name the rows whose AccessKit name is not
    /// their text, then run the picked row.
    pub(in crate::egui_app) fn run(mut self, ui: &Ui, state: &mut State, out: &MenuOutput) {
        for (item, resp) in &out.rows {
            if let Some((_, name)) = self.names.iter().find(|(id, _)| *id == item.id) {
                ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(*name));
            }
        }
        let Some(picked) = &out.picked else { return };
        let k = picked.id.strip_prefix(ROW_ID).and_then(|k| k.parse::<usize>().ok()).filter(|k| *k < self.acts.len());
        match k.map(|k| self.acts.swap_remove(k)) {
            Some(Act::Run(c)) => run_cmd(c, state),
            Some(Act::Layout(r)) => state.layout_request = Some(r),
            Some(Act::PanelSetups) => state.panel_setups_open = true,
            Some(Act::FoldRibbon) => state.set_ribbon_folded(!state.ribbon_view.folded),
            Some(Act::Recent(kind, row)) => recent_drop::pick(state, kind, row),
            Some(Act::Example(path)) => recent_drop::open_example(state, path),
            Some(Act::About) => {
                crate::egui_app::settings_window::open_at(state, crate::egui_app::settings_window::Section::About);
            }
            Some(Act::Queue(k)) => state.pending.push_back(*k),
            Some(Act::Tips) => state.tips_open = true,
            Some(Act::Shortcuts) => state.shortcuts_open = true,
            Some(Act::Guide) => super::app_bar::open_guide(ui, state),
            Some(Act::MoreThemes) => {
                crate::egui_app::settings_window::open_at(state, crate::egui_app::settings_window::Section::Appearance);
            }
            Some(Act::Nothing) | None => {}
        }
    }
}

/// One menu: the table's rows in menu order, a separator between two
/// groups (#4498). The Operation menu lists its section submenus between
/// its first two groups; View lists the Panels and Theme submenus; Help
/// ends with the Help rows.
pub(super) fn menu_items(rows: &mut Rows, state: &State, m: Menu, machine: Kind) -> Vec<Item> {
    let mut out = Vec::new();
    let mut last = None;
    for r in table::menu_rows(m) {
        if last.is_some_and(|g| g != r.group) {
            out.push(Item::sep());
        }
        // The section submenus sit between the setup rows (group 0) and
        // Generate (group 1), as one block with Generate: once, before the
        // group's first row (#3393: the group has a second row).
        if m == Menu::Operation && r.group == 1 && last != Some(1) {
            out.extend(section_items(rows, state, machine));
        }
        last = Some(r.group);
        let item = match r.cmd {
            Cmd::View => {
                let children = view_menus::panels(rows, state);
                rows.submenu(r.label, children)
            }
            Cmd::Theme => {
                let children = view_menus::theme(rows, state);
                rows.submenu(r.label, children)
            }
            c => cmd_item(rows, state, c, r.menu_label),
        };
        out.push(item);
        // #662: the recent files stand under the command that opens a file.
        match r.cmd {
            Cmd::Project => out.extend(recent_drop::project_items(rows, state)),
            Cmd::Model => out.push(recent_drop::model_item(rows, state)),
            _ => {}
        }
    }
    if m == Menu::Help {
        out.extend(help_items(rows));
    }
    out
}

/// #4498: the Operation menu's section submenus, one for each catalog
/// section the machine can run.
fn section_items(rows: &mut Rows, state: &State, machine: Kind) -> Vec<Item> {
    let mut out = Vec::new();
    for (s, kinds) in sections(machine) {
        let mut children = Vec::with_capacity(kinds.len());
        for i in kinds {
            children.push(cmd_item(rows, state, Cmd::Create(i), None));
        }
        out.push(rows.submenu(s.label(), children));
    }
    out
}

/// The catalog sections the machine can run, each with every kind it
/// lists (the pinned ones too: the menu shows the whole catalog).
pub(super) fn sections(machine: Kind) -> Vec<(operation::Section, Vec<usize>)> {
    operation::shown_for(machine)
        .into_iter()
        .map(|s| (s, s.kinds_for(machine)))
        .filter(|(_, kinds)| !kinds.is_empty())
        .collect()
}

/// One command row: the table's menu text (#4498) or else the ribbon's
/// label, the table's shortcut hint, the ribbon's enabled rule, and the
/// reason on hover when it is greyed. Its AccessKit name is its label alone.
pub(super) fn cmd_item(rows: &mut Rows, state: &State, c: Cmd, menu_text: Option<&str>) -> Item {
    let text = menu_text.map_or_else(|| text_of(c), str::to_owned);
    let mut item = rows.item(&text, Act::Run(c));
    if let Some(k) = table::key_hint(c) {
        item = item.key(&k);
    }
    if let Some(name) = super::cmd::access_name(c) {
        rows.names.push((item.id.clone(), name));
    }
    let tip = tip_of(c, state);
    let hover = tip.split('\t').next().unwrap_or_default().to_owned();
    if enabled(c, state) {
        item.tip = (!hover.is_empty()).then_some(hover);
        item
    } else {
        item.off_because(Some(disabled_reason(c, state).map_or(hover, str::to_owned)))
    }
}

/// The version, the build time and the source commit are on this page.
pub(in crate::egui_app) const ABOUT: &str = "About CamCraft";

/// The Help rows, in the kit's Help button and in the Help menu (#4498).
pub(super) fn help_items(rows: &mut Rows) -> Vec<Item> {
    vec![
        rows.item("Tips", Act::Tips),
        rows.item("Keyboard shortcuts", Act::Shortcuts),
        rows.item("User guide", Act::Guide),
        rows.item(ABOUT, Act::About),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #5959: every row of every menu has its own id, and each row id
    /// resolves to the act it was built with.
    #[test]
    fn every_menu_row_has_a_unique_id_and_an_act() {
        let state = State::default();
        let mut rows = Rows::default();
        let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
        let mut all = Vec::new();
        for m in Menu::ALL {
            all.extend(menu_items(&mut rows, &state, m, machine));
        }
        fn walk(items: &[Item], seen: &mut std::collections::HashSet<String>, n: &mut usize) {
            for i in items {
                if i.is_sep() || i.is_heading() {
                    continue;
                }
                assert!(seen.insert(i.id.clone()), "duplicate id {}", i.id);
                if i.children.is_empty() {
                    *n += 1;
                }
                walk(&i.children, seen, n);
            }
        }
        let (mut seen, mut leaves) = (std::collections::HashSet::new(), 0);
        walk(&all, &mut seen, &mut leaves);
        assert_eq!(leaves, rows.acts.len(), "each leaf row has one act");
    }
}
