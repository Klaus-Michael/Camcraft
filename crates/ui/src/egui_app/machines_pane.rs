//! The Machines pane (issue #287, first slice): a dockable, read-only
//! browser of every machine definition the app can name - the shipped
//! library and the document's own `.mch` file - with each machine's
//! grouped properties and its validation, refusal by refusal.
//!
//! Provenance: the workflow is specced from the issue (list, inspect,
//! validate machine configurations); every word and widget here is
//! ours. The catalogue, the sheet and the rules live in the app layer
//! (`camcraft_app::machine::library` / `validate`): this pane only draws
//! what they answer - it reads no file itself.
//!
//! View state only: which row is selected and the cached catalogue are
//! ephemeral like the dock (never a command, never saved). Since #6570 the
//! list, its detail and the actions are the Library page of the Machines
//! window (`machines_window::library`); this file keeps the state, the
//! catalogue's refresh and the words. The dock's Machines tab is retired.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_app::machine::library::{self, MachineEntry, MachineSource};
use camcraft_app::machine::{store, Kind};
use camcraft_app::setup_mount::MachineUse;

use super::library_view::Browse;
use super::machine_file_editor::MachineFileEditor;
use super::machines_window::{Page, rows};
use crate::state::State;

/// The pane's view state.
#[derive(Default)]
pub struct MachinesPane {
    /// The catalogue as last read; `None` = read it on the next draw.
    /// Shared with the list's cached rows, so a new catalogue is a new `Arc`.
    pub list: Option<Arc<Vec<MachineEntry>>>,
    /// The catalogue of the last read: what `selected` points into when
    /// `list` is dropped for a new read.
    last: Option<Arc<Vec<MachineEntry>>>,
    /// The document's machine path the catalogue was read for - a new
    /// mount re-reads it (the document's file is one of the entries).
    pub listed_for: String,
    /// #6570: the machines that the document uses, as last read: a new `Arc`
    /// when one of them changes.
    pub used: Arc<MachineUse>,
    /// The selected row, an index into `list`.
    pub selected: Option<usize>,
    /// The user machines folder: `None` = not resolved yet (resolved
    /// once, `store::user_dir`); `Some(None)` = there is none. Tests
    /// point it at a temp folder.
    pub user_dir: Option<Option<PathBuf>>,
    /// The machine file open in the editor, if any.
    pub editor: Option<MachineFileEditor>,
    /// #6570: the search, the source filter, the order and the open groups.
    pub browse: Browse,
    /// #6570: the list's rows, built when an input changes.
    pub rows: rows::Cache,
    /// #6570: the machine whose row the next frame scrolls into view.
    pub reveal: Option<usize>,
    /// #6570: the page that the Machines window shows.
    pub page: Page,
    /// The last machine file that did not open (#6300): its name and the
    /// reason. The pane says only "Cannot open"; the reason is a row of
    /// the Issues card. Dropped on a new pick, a good open and a re-read,
    /// so it holds one entry at most.
    pub open_error: Option<(String, String)>,
    /// #6570: the Machines window - `None` closed, `Some(setup)` open for
    /// that setup (`""` - the implicit context). View state: never a
    /// command, never saved. What the window starts is a command.
    pub window: Option<String>,
}

impl MachinesPane {
    /// Take a catalogue that was just read.
    pub(crate) fn set_list(&mut self, list: Arc<Vec<MachineEntry>>) {
        self.last = Some(Arc::clone(&list));
        self.list = Some(list);
    }
}

/// The kinds "New..." offers, in the menu's order.
pub(crate) const KINDS: [Kind; 8] = [
    Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma,
    Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm,
];

/// A list row's words: name, then kind, axes and units - unique per
/// entry in practice, and what a test finds the row by.
pub(crate) fn row_label(e: &MachineEntry) -> String {
    let kind = e.kind.map_or("?", |k| k.word());
    let mut axes: String = e.axes.concat();
    axes.push_str(&e.rotaries.concat());
    if axes.is_empty() {
        axes.push('?');
    }
    let mark = if e.is_valid() { "" } else { "  [refused]" };
    let session = session_suffix(&e.source);
    format!("{}  ({kind}, {axes}, {}){session}{mark}", e.name, e.units)
}

pub(super) fn session_suffix(source: &MachineSource) -> &'static str {
    match source {
        MachineSource::File(path) if camcraft_app::session_files::has_machine(path) => " (this session)",
        _ => "",
    }
}

/// The validation heading for an entry.
pub(crate) fn verdict(e: &MachineEntry) -> String {
    match e.refusals.len() {
        0 => "Valid machine".to_owned(),
        1 => "Validation: 1 refusal".to_owned(),
        n => format!("Validation: {n} refusals"),
    }
}

/// Where the machine file dialog ("Load other") starts (#2358): the
/// user machines folder when it exists, else `None` - the dialog's own
/// default.
pub(crate) fn dialog_start(user_dir: Option<&Path>) -> Option<&Path> {
    user_dir.filter(|d| d.is_dir())
}

/// The user machines folder, resolved once (`store::user_dir`) and kept
/// on the pane; tests point it at a temp folder.
pub(crate) fn user_dir(state: &mut State) -> Option<PathBuf> {
    state.machines_pane.user_dir.get_or_insert_with(store::user_dir).clone()
}

/// Make sure the catalogue is current: read once, and again when the
/// document mounts a different machine. The Setup page's library list
/// reads the same catalogue (#2358).
pub(crate) fn refresh(state: &mut State) {
    let p = &mut state.machines_pane;
    if !p.used.holds(&state.world) {
        p.used = Arc::new(MachineUse::read(&state.world));
    }
    if p.list.is_none() || p.listed_for != p.used.mounted {
        let dir = user_dir(state);
        let list = Arc::new(library::enumerate_with(&state.world, dir.as_deref()));
        let p = &mut state.machines_pane;
        let old = p.list.take().or_else(|| p.last.take());
        p.selected = p.selected.zip(old).and_then(|(i, old)| followed(&old, i, &list));
        p.set_list(list);
        p.listed_for.clone_from(&p.used.mounted);
        p.open_error = None;
        seed_stars(state);
    }
}

/// UI owner, 19 Dec: a machine file of the user is starred by default. The
/// files that exist when the catalogue is first read get their star once
/// (a user who had them under "Mine" still sees them under "Favourites");
/// the preferences record that this ran, so an unstar later is respected.
fn seed_stars(state: &mut State) {
    let ids: Vec<String> = state.machines_pane.list.iter().flat_map(|l| l.iter()).filter(|e| matches!(e.source, library::MachineSource::File(_))).map(|e| e.source.mount_path()).collect();
    if state.session_prefs.library.seed_machine_stars(ids.iter().map(String::as_str)) {
        state.persist_prefs();
    }
}

/// A machine file was added (created, imported, duplicated or saved as):
/// star it, as the UI owner decided. The user may unstar it.
pub(crate) fn star_added(state: &mut State, id: &str) {
    if state.session_prefs.library.star_machine(id) {
        state.persist_prefs();
    }
}

/// Where entry `i` of `old` stands in the new catalogue `new`, which can hold
/// its machines at other places. Two entries can name one file (the user
/// folder and the session): the selection stays on the same one of them, and
/// is dropped when their number changed, for then it is not known which.
fn followed(old: &[MachineEntry], i: usize, new: &[MachineEntry]) -> Option<usize> {
    let source = &old.get(i)?.source;
    let places = |list: &[MachineEntry]| -> Vec<usize> { (0..list.len()).filter(|&n| list[n].source == *source).collect() };
    let (before, after) = (places(old), places(new));
    let nth = before.iter().position(|&n| n == i)?;
    if before.len() == after.len() { after.get(nth).copied() } else { None }
}

/// The one word the pane keeps for a machine file that did not open (#6300);
/// the reason is a row of the Issues card (`issues_card::machine_reasons`).
pub(crate) const OPEN_FAILED: &str = "Cannot open - see Issues";

/// The words under a refused machine that cannot be assigned (#6300).
pub(crate) const CANNOT_ASSIGN: &str = "Cannot assign - fails validation";

/// Under a refused machine that is only viewed: its refusals open in the editor.
pub(crate) const VIEWED_HINT: &str = "Edit machine shows each refusal in Issues";

/// The primary action's label in a document without setups.
pub(crate) const USE_FOR_SETUP: &str = "Use for this setup";
