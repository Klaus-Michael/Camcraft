//! The Browser row menus on the kit (#5952): a secondary click, or Shift+F10
//! on a focused row, opens the kit's own menu (`NodeMenu::Items`) with the
//! row's verbs; the kit gives the arrows, Enter and Escape and the
//! accessible names. This file builds the items from the menu rows
//! (`tree_menu::lines`, `fixture_menu::menu_rows`) and runs the picked one
//! as the same undoable command as before. "Stop using as fixture" and a
//! retype are submenus with one confirming child, so Enter on a fresh menu
//! never answers a decision (the child cursor starts on Cancel). #7697: a
//! tool row has no menu any more - the tool library window deletes a tool -
//! so no target stands for a tool.
//! Provenance: our own mapping onto the public menu `Item` of the SolidCraft
//! UI kit (MIT OR Apache-2.0, the pinned rev); no HSMWorks material consulted.

use solidcraft_ui_kit::menu::Item;

use crate::state::{SetupPage, State, TreeMenuTarget};

use super::browser_tree::Leaf;
use super::{fixture_menu, tree_menu};

/// The menu target of row `ix`, if the row has a menu.
pub(super) fn target_of(leaves: &[Leaf], ix: usize) -> Option<TreeMenuTarget> {
    match leaves.get(ix)? {
        Leaf::Op(name) => Some(TreeMenuTarget::Operation(name.clone())),
        Leaf::Entry(name) => Some(TreeMenuTarget::Entry(name.clone())),
        Leaf::SetupOps(_) => Some(TreeMenuTarget::Operations),
        Leaf::Model(name) => Some(TreeMenuTarget::Model { name: name.clone(), row: ix }),
        Leaf::ModelGroup(name) => Some(TreeMenuTarget::ModelGroup { name: name.clone(), row: ix }),
        Leaf::Page(setup, SetupPage::Fixtures) => Some(TreeMenuTarget::Fixtures(setup.clone())),
        _ => None,
    }
}

/// The id of a decision submenu's harmless first child: it closes the menu
/// and queues nothing.
pub(super) const CANCEL: &str = "cancel";

/// A decision's item: a submenu whose first child is "Cancel" (the kit's
/// child cursor starts there) and whose second child runs the command.
fn decision_item(id: &str, text: &str, confirm: &str, on: bool, why: Option<String>) -> Item {
    let cancel = Item::action(CANCEL, "Cancel", "");
    let child = Item::action(id, confirm, "").on(on).off_because(why.clone());
    Item { enabled: on, tip: why, ..Item::submenu(&format!("ask:{id}"), text, "", vec![cancel, child]) }
}

/// The kit items of row `ix`'s menu (built only while the menu is open).
pub(super) fn items(state: &State, leaves: &[Leaf], ix: usize) -> Vec<Item> {
    let Some(target) = target_of(leaves, ix) else { return Vec::new() };
    match &target {
        TreeMenuTarget::Operation(_) | TreeMenuTarget::Operations | TreeMenuTarget::Entry(_) => tree_menu::lines(state, &target)
            .into_iter()
            .map(|line| match (line.code, line.confirm) {
                (None, _) => Item::heading(&line.text),
                (Some(code), Some(confirm)) => decision_item(&code.to_string(), &line.text, &confirm, line.on, None),
                (Some(code), None) => Item::action(&code.to_string(), &line.text, "").on(line.on),
            })
            .collect(),
        _ => fixture_menu::menu_rows(state, &target)
            .into_iter()
            .enumerate()
            .map(|(k, (text, cmd))| {
                let Some(cmd) = cmd else { return Item::heading(&text) };
                let why = fixture_menu::refused(state, &cmd).map(str::to_owned);
                if let Some(confirm) = fixture_menu::decision(&target, &cmd) {
                    let on = why.is_none();
                    return decision_item(&k.to_string(), &text, &confirm, on, why);
                }
                Item::action(&k.to_string(), &text, "").off_because(why)
            })
            .collect(),
    }
}

/// Run the picked item `id` of row `ix`'s menu.
pub(super) fn pick(ctx: &egui::Context, state: &mut State, leaves: &[Leaf], ix: usize, id: &str) {
    let Some(target) = target_of(leaves, ix) else { return };
    // The kit also opens a menu on a press that is no click, which raises no
    // `Act::Menu`: the pick makes the row's setup the active one itself.
    if let Some(Leaf::SetupOps(setup) | Leaf::Page(setup, SetupPage::Fixtures)) = leaves.get(ix) {
        super::browser_pane::focus(state, setup);
    }
    match &target {
        TreeMenuTarget::Operation(_) | TreeMenuTarget::Operations | TreeMenuTarget::Entry(_) => {
            if let Ok(code) = id.parse::<usize>() {
                tree_menu::act(ctx, state, &target, code);
            }
        }
        _ => fixture_menu::pick(state, &target, id),
    }
    state.tree_menu = None;
}
