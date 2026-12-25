//! The saved panel setups on the State (#2339): read once at startup from
//! the per-user `camcraft_app::prefs` setups file, written back on every
//! save, load or delete. They are the person's, not the document's: a
//! saved arrangement is not on the history (Ctrl+Z never undoes it), it
//! does not mark the document changed, and neither New nor Open touches
//! it. The dock itself is the shell's; this module only keeps the store
//! and the file. A corrupt or older file is an empty store with the
//! refusal on the status line - never a crash.
//! Provenance: our own wiring over our own `app::prefs`, shaped like
//! `state_prefs.rs` (#877); no HSMWorks material.

use std::path::{Path, PathBuf};

use camcraft_app::prefs;

use super::State;

impl State {
    /// Startup: the per-user panel-setup file (the real window only - the
    /// headless suites read a named temp file instead).
    pub(crate) fn load_panel_setups(&mut self) {
        let Some(path) = prefs::setups_path() else {
            diag_warn!("panel setups: no config folder - they last for this session only");
            return;
        };
        self.load_panel_setups_from(path);
    }

    /// Read the saved arrangements from `path` and keep writing back there.
    pub fn load_panel_setups_from(&mut self, path: PathBuf) {
        let (setups, note) = prefs::load_setups(&path);
        self.panel_setups_store = Some(path);
        self.panel_setups = setups;
        self.clear_reason("Panel setup");
        if let Some(note) = note {
            self.fail("Panel setup", "panel setups not loaded", note);
        }
    }

    /// Where the saved arrangements are written back, if anywhere.
    #[must_use]
    pub fn panel_setups_path(&self) -> Option<&Path> {
        self.panel_setups_store.as_deref()
    }

    /// `Err` names a write that failed; the arrangement is in memory
    /// either way, so the session keeps working.
    fn persist_panel_setups(&self) -> Result<(), String> {
        let Some(path) = &self.panel_setups_store else {
            return Ok(());
        };
        prefs::save_setups(path, &self.panel_setups)
    }

    /// Save one arrangement under `name` (already validated by
    /// `prefs::setup_name`) and remember it as the last one used.
    pub(crate) fn save_panel_setup(
        &mut self,
        name: &str,
        dock: serde_json::Value,
    ) -> Result<(), String> {
        self.panel_setups.upsert(name, dock);
        self.persist_panel_setups()
    }

    /// Remember the arrangement just loaded, so the next start can show it.
    pub(crate) fn remember_setup(&mut self, name: &str) {
        self.panel_setups.last = Some(name.to_owned());
        self.clear_reason("Panel setup");
        if let Err(why) = self.persist_panel_setups() {
            self.fail("Panel setup", "panel setup choice not written", why);
        }
    }

    /// Keep the arrangement the window closes with (#7841), so the next
    /// start shows the panes where the user left them. Only `at_close`
    /// changes in the file; every other value stays as the file has it at
    /// that moment (a second window may have changed them). The file is written
    /// only when it now reads back clean (or is not there): a file that is
    /// refused (another format, broken JSON, unreadable) or that drops an
    /// entry with a note is left as it is, so a close never loses what this
    /// build could not read. A failed write is logged by
    /// `prefs::save_setups`; the window is closing, so no line would read it.
    pub(crate) fn remember_at_close(&mut self, dock: serde_json::Value) {
        self.panel_setups.at_close = Some(dock);
        let Some(path) = &self.panel_setups_store else { return };
        let (mut on_disk, note) = prefs::load_setups(path);
        if let Some(why) = note {
            diag_warn!("panels at close not written - the file is kept as it is: {why}");
            return;
        }
        // A second window may have saved a setup or turned auto-load off
        // since this one started: the close changes only `at_close` and
        // keeps every other value the file has now. No file: write ours.
        if !path.exists() {
            on_disk = self.panel_setups.clone();
        }
        on_disk.at_close = self.panel_setups.at_close.clone();
        let _ = prefs::save_setups(path, &on_disk);
    }

    /// Forget one saved arrangement.
    pub(crate) fn delete_panel_setup(&mut self, name: &str) -> bool {
        let removed = self.panel_setups.remove(name);
        self.clear_reason("Panel setup");
        if removed && let Err(why) = self.persist_panel_setups() {
            self.fail("Panel setup", "panel setup not written", why);
        }
        removed
    }

    /// The auto-load choice: the person's, written at once.
    pub(crate) fn set_setup_auto_load(&mut self, on: bool) {
        if self.panel_setups.auto_load == on {
            return;
        }
        self.panel_setups.auto_load = on;
        self.clear_reason("Panel setup");
        *self.status = if on {
            String::from("panel setups: the panels open as they were at the last close")
        } else {
            String::from("panel setups: the default layout loads at the next start")
        };
        if let Err(why) = self.persist_panel_setups() {
            self.fail("Panel setup", "panel setup choice not written", why);
        }
    }
}
