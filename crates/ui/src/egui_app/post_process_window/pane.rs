//! #6571: the view state of the Post process window's Library page: the
//! page, what the user browses by, the selected post, the post list as last
//! read and the rows built from it. View state: never saved, never a command.
//! Provenance: our own state; no HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::post_library::PostEntry;
use camcraft_app::post_store;

use super::rows;
use crate::egui_app::library_view::Browse;
use crate::egui_app::machines_window::Page;

/// The detail card's tabs, in order.
pub(crate) const TABS: [&str; 3] = ["Options", "Capabilities", "Used by"];

#[derive(Default)]
pub struct PostPane {
    /// The page that the window shows.
    pub page: Page,
    /// The search, the source filter, the order and the open groups.
    pub browse: Browse,
    /// The selected post, by its id (not by a place in the list: a re-read
    /// can move it).
    pub selected: Option<String>,
    /// The detail card's tab.
    pub tab: usize,
    /// "Show all posts" (#6077): the posts that do not match the mounted
    /// machine are in the list too.
    pub show_all: bool,
    /// The post whose row the next frame scrolls into view.
    pub reveal: Option<String>,
    /// The posts as last read; `None` = read them on the next draw.
    pub entries: Option<Arc<Vec<PostEntry>>>,
    /// What `entries` was read for: the folder scans so far, and the posts
    /// of this session. A new scan or a new session post reads again.
    read_for: (u64, Vec<String>),
    /// The rows built from `entries`.
    pub rows: rows::Cache,
}

impl PostPane {
    /// The post list, read again only when the folder was scanned again, a
    /// session post came or went, or `entries` was dropped (Refresh).
    pub(crate) fn refresh(&mut self) -> Arc<Vec<PostEntry>> {
        let key = (camcraft_app::posting::scan_reads(), camcraft_app::session_files::post_names());
        if self.entries.is_none() || self.read_for != key {
            let scan = super::super::post_pick::folder_scan();
            self.entries = Some(Arc::new(post_store::library(&scan)));
            self.read_for = key;
        }
        self.entries.clone().unwrap_or_default()
    }

    /// The selected entry.
    pub(crate) fn selected_entry(&self) -> Option<&PostEntry> {
        let id = self.selected.as_deref()?;
        self.entries.as_ref()?.iter().find(|e| e.id == id)
    }
}
