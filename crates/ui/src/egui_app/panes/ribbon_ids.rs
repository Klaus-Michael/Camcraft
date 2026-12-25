//! The stable string id of each ribbon command (#5889): the kit ribbon row
//! names its buttons, handles and menu rows by these ids, and the command
//! table's tests read the same ids; our own design notes.

use super::cmd::{Cmd, Group};
use super::table::row_of;

/// A stable id for any command, the registry's included: the table row's
/// id for a fixed command, `operation.create.<label>` for a kind and
/// `operation.section.<label>` for a section door.
pub(in crate::egui_app) fn id_of(c: Cmd) -> String {
    match c {
        Cmd::Create(i) => match camcraft_app::operation::KindInfo::ALL.get(i) {
            Some(k) => format!("operation.create.{}", k.label),
            None => format!("operation.create.{i}"),
        },
        Cmd::Activate(n) => format!("setup.activate.{n}"),
        Cmd::More(s) => format!("operation.section.{}", s.label()),
        other => row_of(other).map_or_else(|| format!("{other:?}"), |r| r.id.to_owned()),
    }
}

/// The command of `id` in `plan`, if one of its groups holds it as a button
/// or in its menu.
pub(in crate::egui_app) fn cmd_of(plan: &[Group], id: &str) -> Option<Cmd> {
    plan.iter().flat_map(|g| g.cells.iter().chain(&g.menu).copied()).find(|c| id_of(*c) == id)
}
