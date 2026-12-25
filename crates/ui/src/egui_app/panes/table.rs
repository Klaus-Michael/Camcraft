//! The shell's one command table (#4484): each fixed command's id, label,
//! ribbon group, menu group and shortcut, read by the ribbon, the menu bar
//! and the keyboard layer alike; our own design notes (desktop menu-bar
//! convention), no third-party text.

use egui::{InputState, Key};

use crate::shortcut_keys::chord;

use super::cmd::Cmd;
use crate::egui_app::viewport_bar::Nav;

/// The ribbon's anchor group captions. The Create groups between them come
/// from the operation registry (`ribbon_plan`), not from this table.
pub(in crate::egui_app) const FILE: &str = "File";
pub(in crate::egui_app) const SETUP: &str = "Setup";
pub(in crate::egui_app) const MODIFY: &str = "Modify";
pub(in crate::egui_app) const INSPECT: &str = "Inspect";
pub(in crate::egui_app) const VIEW: &str = "View";

/// The menu bar's top-level menus, in bar order (#4498: the revD set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Menu {
    File,
    Edit,
    /// Panels and Theme (submenus), then the viewport commands.
    View,
    /// Setups, Stock, Origin; the operation kinds (one submenu for each
    /// catalog section) and Generate; Simulate, Paths, Deviate.
    Operation,
    /// The tool library (the pane and page switches).
    Window,
    /// Tips and the user guide; no table row (they are not commands).
    Help,
}

impl Menu {
    #[cfg(test)]
    pub(in crate::egui_app) const ALL: [Menu; 6] =
        [Menu::File, Menu::Edit, Menu::View, Menu::Operation, Menu::Window, Menu::Help];

    pub(in crate::egui_app) const fn title(self) -> &'static str {
        match self {
            Menu::File => "File",
            Menu::Edit => "Edit",
            Menu::View => "View",
            Menu::Operation => "Operations",
            Menu::Window => "Window",
            Menu::Help => "Help",
        }
    }
}

/// One keyboard shortcut. `None` in a modifier slot means "either state";
/// `typing` lets the key fire while a text field has focus (only the
/// history keys do, the imgui `WantTextInput` law).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) struct Shortcut {
    pub key: Key,
    pub command: Option<bool>,
    pub shift: Option<bool>,
    pub alt: Option<bool>,
    pub typing: bool,
    /// The hint after the command key (`chord`), or the whole hint for a
    /// key without the command modifier.
    pub text: &'static str,
}

const fn slot(want: Option<bool>, have: bool) -> bool {
    match want {
        Some(w) => w == have,
        None => true,
    }
}

#[cfg(test)]
const fn meet(a: Option<bool>, b: Option<bool>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

impl Shortcut {
    /// The key in this frame's input, with its modifiers and focus rule.
    pub(in crate::egui_app) fn fires(&self, i: &InputState, typing: bool) -> bool {
        i.key_pressed(self.key)
            && (self.typing || !typing)
            && slot(self.command, i.modifiers.command)
            && slot(self.shift, i.modifiers.shift)
            && slot(self.alt, i.modifiers.alt)
    }

    /// Can one key press fire both shortcuts? The duplicate test's word.
    #[cfg(test)]
    pub(in crate::egui_app) fn overlaps(&self, other: &Shortcut) -> bool {
        self.key == other.key
            && meet(self.command, other.command)
            && meet(self.shift, other.shift)
            && meet(self.alt, other.alt)
    }

    /// The platform hint: `Cmd+S` on macOS, `Ctrl+S` elsewhere, `Del`.
    pub(in crate::egui_app) fn hint(&self) -> String {
        if self.command == Some(true) { chord(self.text) } else { self.text.to_owned() }
    }
}

/// One command of the shell.
#[derive(Clone, Copy, Debug)]
pub(in crate::egui_app) struct Row {
    pub cmd: Cmd,
    /// Stable id (tests, a later command search).
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: &'static str,
    pub label: &'static str,
    /// The anchor group of the old one-row ribbon (#5500: the tests' catalogue).
    #[cfg_attr(not(test), allow(dead_code))]
    pub ribbon: Option<&'static str>,
    /// The menu that lists the command, if any.
    pub menu: Option<Menu>,
    pub key: Option<Shortcut>,
    /// #4498: the menu row's own text, where it differs from the ribbon's
    /// short caption. A row that opens a dialog ends with "…" (the desktop
    /// menu convention); a row that acts at once does not.
    pub menu_label: Option<&'static str>,
    /// #4498: the row's group inside its menu. The menu lists the groups
    /// in ascending order, with a separator between two groups.
    pub group: u8,
    /// #4498: the row's place inside its group where it differs from the
    /// table order (the ribbon keeps the table order).
    pub order: u8,
}

impl Row {
    /// The row with its own menu text.
    const fn menu_text(self, text: &'static str) -> Row {
        Row { menu_label: Some(text), ..self }
    }

    /// The row at place `n` inside its menu group.
    const fn order(self, n: u8) -> Row {
        Row { order: n, ..self }
    }

    /// The row in group `g` of its menu.
    const fn group(self, g: u8) -> Row {
        Row { group: g, ..self }
    }
}

const fn ctrl(key: Key, shift: Option<bool>, text: &'static str) -> Option<Shortcut> {
    Some(Shortcut { key, command: Some(true), shift, alt: None, typing: false, text })
}

const fn bare(key: Key, text: &'static str) -> Option<Shortcut> {
    Some(Shortcut { key, command: Some(false), shift: None, alt: Some(false), typing: false, text })
}

const fn row(
    cmd: Cmd,
    id: &'static str,
    label: &'static str,
    ribbon: Option<&'static str>,
    menu: Option<Menu>,
    key: Option<Shortcut>,
) -> Row {
    Row { cmd, id, label, ribbon, menu, key, menu_label: None, group: 0, order: 0 }
}

/// The table. Row order is ribbon order inside a group and menu order
/// inside a menu. `Cmd::Create` and `Cmd::More` are the registry's
/// (`camcraft_app::operation`), so they have no row here.
pub(in crate::egui_app) const TABLE: &[Row] = &[
    // #4498: File groups New, Open… | Save, Save As… | Import model… |
    // Post… | Settings… | Quit.
    row(Cmd::New, "file.new", "New", Some(FILE), Some(Menu::File), ctrl(Key::N, None, "N")),
    row(Cmd::Model, "file.model", "Model", Some(FILE), Some(Menu::File), ctrl(Key::I, Some(false), "I"))
        .menu_text("Import model…")
        .group(2),
    row(Cmd::Project, "file.project", "Open", Some(FILE), Some(Menu::File), ctrl(Key::O, Some(false), "O"))
        .menu_text("Open…"),
    row(Cmd::Save, "file.save", "Save", Some(FILE), Some(Menu::File), ctrl(Key::S, Some(false), "S")).group(1),
    row(Cmd::SaveAs, "file.save_as", "Save As", Some(FILE), Some(Menu::File), ctrl(Key::S, Some(true), "Shift+S"))
        .menu_text("Save As…")
        .group(1),
    row(Cmd::Post, "file.post", "Post", Some(FILE), Some(Menu::File), ctrl(Key::P, None, "P")).menu_text("Post…").group(3),
    // #4493: the top band's Settings button is its ribbon entry.
    row(Cmd::Settings, "file.settings", "Settings…", None, Some(Menu::File), None).group(4),
    row(Cmd::Quit, "file.quit", "Quit", None, Some(Menu::File), ctrl(Key::Q, None, "Q")).group(5),
    row(Cmd::Setups, "setup.setups", "Setups", Some(SETUP), Some(Menu::Operation), None),
    row(Cmd::Stock, "setup.stock", "Stock", Some(SETUP), Some(Menu::Operation), None),
    row(Cmd::Origin, "setup.origin", "Origin", Some(SETUP), Some(Menu::Operation), None),
    row(Cmd::Tools, "setup.tools", "Tools", Some(SETUP), Some(Menu::Window), None),
    // Undo and redo fire while typing too (the history keys).
    row(
        Cmd::Undo,
        "edit.undo",
        "Undo",
        Some(MODIFY),
        Some(Menu::Edit),
        Some(Shortcut { key: Key::Z, command: Some(true), shift: Some(false), alt: Some(false), typing: true, text: "Z" }),
    ),
    // Ctrl+Y and Ctrl+Shift+Y both redo (imgui law).
    row(
        Cmd::Redo,
        "edit.redo",
        "Redo",
        Some(MODIFY),
        Some(Menu::Edit),
        Some(Shortcut { key: Key::Y, command: Some(true), shift: None, alt: None, typing: true, text: "Y" }),
    ),
    // #4498: "Generate", the word of the status "Needs regenerate" (#4245).
    row(Cmd::Run, "operation.run", "Generate", Some(MODIFY), Some(Menu::Operation), ctrl(Key::G, Some(false), "G")).group(1),
    row(Cmd::RegenerateStale, "operation.regenerate_stale", "Regenerate stale", Some(MODIFY), Some(Menu::Operation), None).group(1),
    row(Cmd::RegenerateAll, "operation.regenerate_all", "Regenerate all", Some(MODIFY), Some(Menu::Operation), None).group(1),
    // #3393: a menu row that opens a dialog, after Generate.
    row(Cmd::ApplyCutRecipe, "operation.apply_cut_recipe", "Apply Cut Recipe…", None, Some(Menu::Operation), None)
        .group(1)
        .order(1),
    // #4498: Edit groups Undo, Redo | Copy, Paste, Delete.
    row(Cmd::Copy, "edit.copy", "Copy", None, Some(Menu::Edit), ctrl(Key::C, None, "C")).group(1),
    row(Cmd::Paste, "edit.paste", "Paste", None, Some(Menu::Edit), ctrl(Key::V, None, "V")).group(1),
    row(
        Cmd::Delete,
        "edit.delete",
        "Delete",
        Some(MODIFY),
        Some(Menu::Edit),
        Some(Shortcut { key: Key::Delete, command: None, shift: None, alt: None, typing: false, text: "Del" }),
    )
    .group(1),
    // #4498: Frame fits the view, so it is a View row (group 1).
    row(Cmd::Frame, "inspect.frame", "Frame", Some(INSPECT), Some(Menu::View), bare(Key::F, "F")).group(1),
    row(Cmd::Paths, "inspect.paths", "Paths", Some(INSPECT), Some(Menu::Operation), None).group(2).order(1),
    row(Cmd::Simulate, "inspect.simulate", "Simulate", Some(INSPECT), Some(Menu::Operation), ctrl(Key::M, Some(false), "M")).group(2),
    row(Cmd::Deviate, "inspect.deviate", "Deviate", Some(INSPECT), Some(Menu::Operation), None).group(2).order(2),
    row(Cmd::View, "view.panels", "Panels", Some(VIEW), Some(Menu::View), None),
    row(Cmd::Theme, "view.theme", "Theme", Some(VIEW), Some(Menu::View), None),
    // #434: bare P flips perspective/ortho (Ctrl+P is the post lane).
    row(Cmd::Projection, "view.projection", "Toggle projection", None, Some(Menu::View), bare(Key::P, "P")).group(1),
    // #6941: bare I ("inspect") arms or closes Measure (Ctrl+I imports a model).
    row(Cmd::Measure, "view.measure", "Measure features", None, Some(Menu::View), bare(Key::I, "I")).group(1),
    // #5892: the standard views and the camera tools: the viewport toolbar's
    // buttons are these rows, so the menu and the bar run one command.
    row(Cmd::Nav(Nav::Front), "view.front", "Front view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Back), "view.back", "Back view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Left), "view.left", "Left view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Right), "view.right", "Right view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Top), "view.top", "Top view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Bottom), "view.bottom", "Bottom view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Iso), "view.iso", "Isometric view", None, Some(Menu::View), None).group(2),
    row(Cmd::Nav(Nav::Orbit), "view.orbit", "Orbit tool", None, Some(Menu::View), None).group(3),
    row(Cmd::Nav(Nav::Pan), "view.pan", "Pan tool", None, Some(Menu::View), None).group(3),
    row(Cmd::Nav(Nav::Zoom), "view.zoom", "Zoom tool", None, Some(Menu::View), None).group(3),
    row(Cmd::Nav(Nav::Wire), "view.wireframe", "Switch wireframe", None, Some(Menu::View), None).group(3),
];

/// The table row of a fixed command; `None` for the registry's commands.
pub(in crate::egui_app) fn row_of(c: Cmd) -> Option<&'static Row> {
    TABLE.iter().find(|r| r.cmd == c)
}

/// The commands of one ribbon anchor group, in table order.
#[cfg(test)]
pub(in crate::egui_app) fn ribbon_group(title: &str) -> Vec<Cmd> {
    TABLE.iter().filter(|r| r.ribbon == Some(title)).map(|r| r.cmd).collect()
}

/// #4498: the rows of one menu in menu order: by group, then by `order`, and in table order
/// inside that.
pub(in crate::egui_app) fn menu_rows(m: Menu) -> Vec<&'static Row> {
    let mut rows: Vec<&'static Row> = TABLE.iter().filter(|r| r.menu == Some(m)).collect();
    rows.sort_by_key(|r| (r.group, r.order));
    rows
}

/// The shortcut hint of a command, if it has a key.
pub(in crate::egui_app) fn key_hint(c: Cmd) -> Option<String> {
    row_of(c).and_then(|r| r.key).map(|k| k.hint())
}

/// A stable id for any command (#5889: the kit ribbon's handles read it,
/// so it lives in `ribbon_ids`).
#[cfg(test)]
pub(in crate::egui_app) fn id_of(c: Cmd) -> String {
    super::ribbon_ids::id_of(c)
}
