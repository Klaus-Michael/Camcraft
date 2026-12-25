//! The recent files (issue #662) in the File menu: "Open recent" under
//! Open… (projects) and "Import recent" under Import model… (models; #1876:
//! a model is imported, not opened), and "Open example" when example
//! projects are installed beside the program. A list has the files newest
//! first by name (full path on hover; a gone file says "(missing)" and is
//! refused by name), then "Clear recent". Before flow slice 21 the lists
//! hung under the ribbon's Open and Model buttons. A pick queues
//! `OpenRecent` / `ClearRecent`, so the unsaved-changes rule and the import
//! worker are Open's and Import's own. The rows are the kit's (#5959).
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no HSMWorks material.

use std::path::{Path, PathBuf};

use camcraft_app::recent::{RecentEntry, RecentKind};
use solidcraft_ui_kit::Item;

use super::panes::menu_rows::{Act, Rows};
use crate::state::{CommandKind, State};

/// The submenus of the File menu.
pub(super) const OPEN_RECENT: &str = "Open recent";
pub(super) const IMPORT_RECENT: &str = "Import recent";
pub(super) const OPEN_EXAMPLE: &str = "Open example";
/// The last row of a recent list.
pub(super) const CLEAR: &str = "Clear recent";
/// The hover of a greyed Open example row: the folder has no project.
pub(super) const NO_EXAMPLES: &str = "No example projects";
/// The hover of a greyed recent list.
pub(super) const NO_RECENT: &str = "No recent files";

/// One row of a recent-files list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RecentRow {
    /// A remembered file.
    Entry(RecentEntry),
    /// Empty this list.
    Clear,
}

/// The submenu of one recent list; one greyed row with its reason when the
/// list is empty.
fn recent(rows: &mut Rows, state: &State, kind: RecentKind, label: &str) -> Item {
    let entries = state.recent_entries(kind);
    if entries.is_empty() {
        return rows.item(label, Act::Nothing).off_because(Some(NO_RECENT.to_owned()));
    }
    let mut items = Vec::with_capacity(entries.len() + 2);
    for e in entries {
        // A gone file stays pickable: the pick refuses it by name.
        let text = if e.missing { format!("{} (missing)", e.name) } else { e.name.clone() };
        let tip = Some(e.path.display().to_string());
        items.push(Item { tip, ..rows.item(&text, Act::Recent(kind, RecentRow::Entry(e))) });
    }
    items.push(Item::sep());
    items.push(rows.item(CLEAR, Act::Recent(kind, RecentRow::Clear)));
    rows.submenu(label, items)
}

/// The rows under File > Open…: the recent projects, and the examples when
/// their folder is installed.
pub(super) fn project_items(rows: &mut Rows, state: &State) -> Vec<Item> {
    let mut out = vec![recent(rows, state, RecentKind::Project, OPEN_RECENT)];
    if let Some(dir) = example_directory(state) {
        let mut files = Vec::new();
        for path in example_projects(&dir) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            files.push(rows.item(&name, Act::Example(path)));
        }
        // An empty folder greys the row and says why on hover.
        out.push(if files.is_empty() {
            rows.item(OPEN_EXAMPLE, Act::Nothing).off_because(Some(NO_EXAMPLES.to_owned()))
        } else {
            rows.submenu(OPEN_EXAMPLE, files)
        });
    }
    out
}

/// The row under File > Import model…: the recent models.
pub(super) fn model_item(rows: &mut Rows, state: &State) -> Item {
    recent(rows, state, RecentKind::Model, IMPORT_RECENT)
}

/// A picked row of a recent list.
pub(super) fn pick(state: &mut State, kind: RecentKind, row: RecentRow) {
    match row {
        // Refused by name, never a crash: the file is gone.
        RecentRow::Entry(e) if e.missing => state.fail("Open", "open refused", e.refusal(kind)),
        RecentRow::Entry(e) => state.pending.push_back(CommandKind::OpenRecent(kind, e.path)),
        RecentRow::Clear => state.pending.push_back(CommandKind::ClearRecent(kind)),
    }
}

/// A picked example project: it opens as a recent project does.
pub(super) fn open_example(state: &mut State, path: PathBuf) {
    state.pending.push_back(CommandKind::OpenRecent(RecentKind::Project, path));
}

/// Installed packages keep examples beside the executable, independent of CWD.
fn example_directory(state: &State) -> Option<PathBuf> {
    if state.browser_build {
        return None;
    }
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(err) => {
            diag_warn!("Open example: cannot locate the executable: {err}");
            return None;
        }
    };
    let directory = executable.parent()?.join("examples");
    // Keep packaged-directory fixtures local to their test thread.
    #[cfg(test)]
    let directory = example_tests::directory_override().unwrap_or(directory);
    directory.is_dir().then_some(directory)
}

/// List direct project files only; keep package order stable across platforms.
fn example_projects(directory: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(err) => {
            diag_warn!("Open example: cannot read {}: {err}", directory.display());
            return Vec::new();
        }
    };
    let mut paths = Vec::new();
    for entry in entries {
        match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?))) {
            Ok((path, kind)) if kind.is_file() && camcraft_app::project::extension::is_project_path(&path) => paths.push(path),
            Ok(_) => {},
            Err(err) => diag_warn!("Open example: cannot read an entry in {}: {err}", directory.display()),
        }
    }
    paths.sort();
    paths
}

#[cfg(test)]
#[path = "../../tests/open_examples/mod.rs"]
mod example_tests;
