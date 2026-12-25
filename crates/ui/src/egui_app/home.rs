//! The start page (#2384): a Home button in the application bar (#5232),
//! and a page over the dock that lists the recent projects. A click on a
//! project opens it through Open's own command (`OpenRecent`, so the
//! unsaved-changes prompt is Open's); a gone file is marked "Missing" and
//! its click is refused by name in the status strip (the kit's row has no
//! disabled state, #5961). The page shows at a start with no file named, and it
//! closes by itself when the document changes (an open, New, an import,
//! any command), so a refused open or a cancelled prompt keeps it up.
//! The page and its door are view state: no command, no undo. The list
//! is the user's recent list (#662, user settings), never the project.
//! Since #5961 the page is drawn by the SolidCraft kit's `start_page::show`
//! (the rail, the action tiles and the recent files); this file gives the
//! kit its data and runs what it returns through the same commands.
//! Provenance: our own data over the kit's public page component (used
//! with the maintainers' permission, decision 655). No HSMWorks material.

use std::borrow::Cow;

use camcraft_app::recent::RecentKind;
use egui::Ui;
use solidcraft_ui_kit::start_page::{self, Back, Body, Page, RailEntry, RailItem, Recent, Start, Tile, Tiles};

use crate::actions;
use crate::state::{CommandKind, State};

/// The application bar's button (and its AccessKit label).
pub(crate) const HOME: &str = "Home";
/// The page's heading.
pub(crate) const TITLE: &str = "Start";
/// The line that stands for an empty list.
pub(crate) const NO_RECENT: &str = "No recent projects";
/// The page's actions.
pub(crate) const NEW: &str = "New project";
pub(crate) const OPEN: &str = "Open project…";
pub(crate) const BACK: &str = "Back to";

/// Show the page over the document as it stands now.
pub(crate) fn open(state: &mut State) {
    state.home_page = Some(state.doc_version);
}

/// Hide the page.
pub(crate) fn close(state: &mut State) {
    state.home_page = None;
}

/// The page is up: it was opened, and the document is still the one it
/// opened over. A changed document closes it here.
pub(crate) fn is_open(state: &mut State) -> bool {
    match state.home_page {
        Some(v) if v == state.doc_version => true,
        Some(_) => {
            close(state);
            false
        }
        None => false,
    }
}

/// At a start: the page shows when the command line names no file.
pub(crate) fn at_start(state: &mut State, files: &[String]) {
    if files.is_empty() {
        open(state);
    }
}

/// What a gone file's row says in its `when` field.
pub(crate) const MISSING: &str = "Missing";

/// A stored path as the page shows it. The list keeps canonical paths,
/// which carry the `\\?\` verbatim prefix on Windows; the page shows the
/// plain form (`\\?\UNC\server\share` as `\\server\share`). Display
/// only: the open uses the stored path.
pub(crate) fn shown_path(path: &std::path::Path) -> String {
    let s = path.display().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        s
    }
}

/// What a click on the page asks for.
enum Pick {
    Recent(std::path::PathBuf),
    New,
    Open,
    Back,
    /// The rail's row of the page that is already shown: nothing to do.
    Stay,
}

/// The rail's one entry, and the page's id in the kit's registry.
const RAIL_HOME: &str = "start:home";

/// The kit's tile for one action.
fn tile(id: &'static str, icon: &'static str, title: &'static str, hint: &'static str, primary: bool, chosen: Pick) -> Tile<'static, Pick> {
    Tile { id: id.into(), icon: icon.into(), title: title.into(), hint: hint.into(), primary, chosen }
}

/// Whether Escape is the Back row's key now. Not while Open's
/// unsaved-changes prompt is up (Escape is its Cancel), nor while a kit
/// window that Escape closes is up over the page (#5958: Tips, Keyboard
/// shortcuts, Panel setups, the API key entry). The kit itself leaves
/// Escape alone while an egui popup or a kit menu is open.
fn escape_is_back(state: &State) -> bool {
    state.unsaved_prompt.is_none()
        && !state.tips_open
        && !state.shortcuts_open
        && !state.panel_setups_open
        && !state.ai_chat.settings.editing
}

/// The page, in place of the dock: the kit draws it, and what it returns
/// goes to the same commands as before.
pub(super) fn page(ui: &mut Ui, state: &mut State) {
    let recent = state
        .recent_entries(RecentKind::Project)
        .into_iter()
        .map(|e| Recent {
            title: e.name.into(),
            path: shown_path(&e.path).into(),
            when: if e.missing { MISSING.into() } else { "".into() },
            kind: "Project".into(),
            security: None,
            thumbnail: None,
            thumbnail_failed: false,
            chosen: Pick::Recent(e.path),
            menu: Vec::new(),
        })
        .collect();
    let document = state.project_path.as_deref().and_then(|p| p.file_name()).map_or_else(|| "Untitled".to_owned(), |n| n.to_string_lossy().into_owned());
    let tip = super::tips::start_tip_text(state, ui.ctx());
    let page = Page {
        id: "start",
        name: TITLE.into(),
        interactive: true,
        back: Some(Back { template: format!("{BACK} {{name}}").into(), document: document.into(), shortcut: "Esc".into(), chosen: Pick::Back, escape: escape_is_back(state) }),
        rail: vec![RailItem::Entry(RailEntry { id: RAIL_HOME.into(), label: TITLE.into(), shortcut: "".into(), selected: true, enabled: true, chosen: Pick::Stay })],
        title: TITLE.into(),
        hint: tip.as_deref().map_or(Cow::Borrowed("Open a project or start a new one"), Cow::Borrowed),
        error: None,
        body: Body::Start(Box::new(Start {
            banner: None,
            actions_title: "Start".into(),
            actions: Tiles {
                grid: "start_new",
                tiles: vec![
                    tile("start:open", "folder", OPEN, "Choose a project file", true, Pick::Open),
                    tile("start:new", "new", NEW, "Start an empty project", false, Pick::New),
                ],
            },
            recent_title: "Recent projects".into(),
            recent_empty: NO_RECENT.into(),
            recent,
            samples_title: "".into(),
            samples: Vec::new(),
        })),
    };
    match start_page::show(ui, page) {
        // The page stays up until the document changes: a refused open
        // or a cancelled unsaved-changes prompt leaves it on screen.
        Some(Pick::Recent(path)) => state.pending.push_back(CommandKind::OpenRecent(RecentKind::Project, path)),
        Some(Pick::New) => actions::new_document(state),
        Some(Pick::Open) => actions::open_project(state),
        Some(Pick::Back) => close(state),
        Some(Pick::Stay) | None => {}
    }
}
