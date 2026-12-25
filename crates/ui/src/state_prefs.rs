//! The theme and colour-vision preferences on the State (issue #877):
//! read once at startup from the per-user `camcraft_app::prefs` file,
//! written back on every pick, held in the session's `SessionPrefs`
//! (#6893), never in a document world. They are the person's, not the
//! document's: a pick is not on the history (Ctrl+Z never undoes it),
//! it does not mark the document changed, and neither New nor Open
//! touches it. Each pick is still validated before it is set - a missing
//! or corrupt theme file and a colour-vision mode that fails its gate on
//! the live theme are refused by name on the status line.
//! Provenance: our own wiring over our own `app::prefs`, shaped like
//! `state_recent.rs` (#662); no HSMWorks material.

use std::path::{Path, PathBuf};

use camcraft_app::commands::{check_theme, color_vision_of, color_vision_set, theme_of, theme_set};
use camcraft_app::prefs::{self, SessionPrefs, ViewPrefs};
use camcraft_app::schema::{ColorVision, ThemeRef};

use super::{ErrorScope, State, titled};
use crate::egui_app::{colorvision, theme, theme_files};

impl State {
    /// Startup: the per-user preferences file (the real window only - the
    /// headless suites never touch the user's file).
    pub(crate) fn load_prefs(&mut self) {
        let Some(path) = prefs::store_path() else {
            diag_warn!("preferences: no config folder - the theme and colour vision last for this session only");
            return;
        };
        self.load_prefs_from(path);
    }

    /// Read the preferences from `path`, wear them, and keep writing back
    /// there. A stored colour-vision mode is gated against the theme it
    /// lands on, as a pick is; one that fails stays Off, named.
    pub fn load_prefs_from(&mut self, path: PathBuf) {
        // #5964: the kit's theme ids are built-ins before a stored one is read.
        theme_files::install();
        let (stored, note) = prefs::load(&path);
        self.prefs_store = Some(path);
        self.import_tool_holders = !stored.skip_tool_holders;
        self.ai_chat.offline_only = stored.ai_offline_only;
        self.component_lib.custom = stored.component_library_dir.map(PathBuf::from);
        self.reload_component_library();
        self.check_for_updates = stored.check_for_updates;
        self.show_start_tip = stored.show_start_tip;
        self.reopen_last_project = stored.reopen_last_project;
        self.regenerate_linked = stored.regenerate_linked;
        self.session_prefs.library = stored.library;
        self.debug_v2_paths = stored.debug_v2_paths;
        // #6717: the 3D mouse choices (the reader reads the device, the
        // shell's frame applies them by these).
        self.space_mouse_enabled = stored.space_mouse_enabled;
        self.space_mouse_roll = stored.space_mouse_roll;
        self.space_mouse_speed = stored.space_mouse_speed;
        self.space_mouse_invert = stored.space_mouse_invert;
        self.debug_op_graph = stored.debug_op_graph;
        self.viewport_toolbar = stored.viewport_toolbar;
        // #853 Part 2: the language seam lives in `state_prefs_language.rs`
        // (the 400-line law): the environment override wins for this run, a
        // stored tag sets the language (a stated tag loads as pinned, so an
        // unrelated save never erases it), and with neither the system
        // locale applies.
        self.wear_language(stored.language.as_deref(), stored.language_pinned);
        let (mapping, mapping_note) = crate::egui_app::nav_presets::checked(stored.mouse_mapping);
        self.mouse_mapping = mapping;
        self.wheel = stored.wheel.clamped();
        self.last_update_check_utc = stored.last_update_check_utc;
        if !self.check_for_updates {
            self.update_available = None;
        }
        theme_set(&mut self.session_prefs, &stored.theme);
        let tokens = theme_files::resolve(&mut self.theme_cache, &stored.theme)
            .map_or_else(|_| theme::current(), |(t, _)| t);
        let mut notes: Vec<String> = note.into_iter().chain(mapping_note).collect();
        match colorvision::gate(stored.color_vision, &tokens) {
            Some(why) => notes.push(format!("colour vision {} not restored: {why}", stored.color_vision.label())),
            None => color_vision_set(&mut self.session_prefs, stored.color_vision),
        }
        if !notes.is_empty() {
            *self.status = notes.join("; ");
        }
    }

    /// #7382: put the "DEBUGGING V2 PATHS" choice on the document's world,
    /// where each generate reads it (a new or opened document starts
    /// without it, so this runs each frame). Writes only on a change.
    pub(crate) fn sync_planner_choice(&self) {
        use camcraft_app::operation::planner_choice;
        if planner_choice::planner_choice(&self.world) != self.debug_v2_paths {
            planner_choice::set_planner_choice(&self.world, self.debug_v2_paths);
        }
    }

    /// Where the preferences are written back, if anywhere.
    #[must_use]
    pub fn prefs_path(&self) -> Option<&Path> {
        self.prefs_store.as_deref()
    }

    pub(crate) fn persist_prefs(&mut self) {
        // #5957: the Settings window holds the file until Apply or OK.
        if self.prefs_hold.skip_prefs() {
            return;
        }
        // #6303: the refusal is logged where it happens (app::prefs::save)
        // and named here; the choice in force stays right for this session
        // either way, and the next pick writes again. The failed reason
        // stands as one Issues-card row until a write lands (#6303).
        match self.save_prefs() {
            Ok(()) => self.prefs_save_failure = None,
            Err(why) => {
                // The word only; the reason is the row of the Issues card.
                diag_warn!("preferences not saved: {why}");
                *self.status = crate::status_reasons::word_line("preferences not saved");
                self.prefs_save_failure = Some(why);
            }
        }
    }

    /// Write the preferences file now; the refusal when it cannot be
    /// written (#5957: the Settings window's Apply and OK name it).
    pub(super) fn save_prefs(&self) -> Result<(), String> {
        let Some(path) = &self.prefs_store else { return Ok(()) };
        // #1873, #3812: the cadmpeg path is kept by its own setter
        // (`set_cadmpeg_path`, #1876) and no control sets the external MCP
        // servers yet, so a save keeps what the file states: the external
        // MCP servers as its text, refused entries included.
        let stated = prefs::load(path).0;
        // #853 Part 2: the language save rule lives in
        // `state_prefs_language.rs` (the 400-line law).
        let (language, language_pinned) = self.language_for_save(&stated);
        let now = ViewPrefs {
            theme: theme_of(&self.session_prefs),
            color_vision: color_vision_of(&self.session_prefs),
            skip_tool_holders: !self.import_tool_holders,
            ai_offline_only: self.ai_chat.offline_only,
            cadmpeg_path: stated.cadmpeg_path,
            component_library_dir: self.component_lib.custom.as_ref().map(|p| p.to_string_lossy().into_owned()),
            check_for_updates: self.check_for_updates,
            show_start_tip: self.show_start_tip,
            reopen_last_project: self.reopen_last_project,
            last_update_check_utc: self.last_update_check_utc,
            viewport_toolbar: self.viewport_toolbar.clone(),
            mouse_mapping: self.mouse_mapping.clone(),
            wheel: self.wheel.clone(),
            regenerate_linked: self.regenerate_linked,
            library: self.session_prefs.library.clone(),
            debug_v2_paths: self.debug_v2_paths,
            space_mouse_enabled: self.space_mouse_enabled,
            space_mouse_roll: self.space_mouse_roll,
            space_mouse_speed: self.space_mouse_speed,
            space_mouse_invert: self.space_mouse_invert,
            debug_op_graph: self.debug_op_graph,
            language,
            language_pinned,
            external_mcp_servers: stated.external_mcp_servers,
            external_mcp_servers_stated: stated.external_mcp_servers_stated,
        };
        prefs::save(path, &now)
    }

    /// Choose the theme. The cheap existence law (`check_theme`) and the
    /// full parse - which the app cannot name (layering: the JSON reader
    /// lives on the surface side) - both run HERE, so a corrupt theme is a
    /// visible refusal at the pick and is never set or stored. The look
    /// itself lands on the next `sync_theme`.
    pub(super) fn select_theme(&mut self, next: ThemeRef) {
        theme_files::install();
        // A file is parsed first (its refusal names the parse rule); a
        // name is checked by the document's law first.
        let file = matches!(next, ThemeRef::File(_));
        if !file && let Err(why) = check_theme(&next) {
            self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
            return;
        }
        // The parse and the colour-vision gate run at the pick, before
        // anything is set (#5964, as `select_color_vision` does): a theme
        // the active remap cannot read is refused and changes nothing.
        let tokens = match theme_files::resolve(&mut self.theme_cache, &next) {
            Ok((tokens, _)) => tokens,
            Err(why) => {
                self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
                return;
            }
        };
        if let Some(why) = colorvision::gate(color_vision_of(&self.session_prefs), &tokens) {
            self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
            return;
        }
        if file && let Err(why) = check_theme(&next) {
            self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
            return;
        }
        // The status goes first: a refused write (#6303) then keeps the
        // last word on the line.
        let changed = theme_of(&self.session_prefs) != next;
        if changed {
            theme_set(&mut self.session_prefs, &next);
        }
        *self.status = format!("theme: {}", theme_label(&self.session_prefs));
        if changed {
            self.persist_prefs();
        }
    }

    /// Choose the colour-vision remap, `select_theme`'s twin: the surface
    /// owns the palette and the gate (layering - app holds only the
    /// reference), so the gate runs HERE against the live table and a
    /// failing mode is a visible refusal at the pick.
    pub(super) fn select_color_vision(&mut self, next: ColorVision) {
        if let Some(why) = colorvision::gate(next, &theme::current()) {
            self.refuse(ErrorScope::Setup, format!("colour vision not selected: {why}"));
            return;
        }
        let changed = color_vision_of(&self.session_prefs) != next;
        if changed {
            color_vision_set(&mut self.session_prefs, next);
        }
        *self.status = format!("colour vision: {}", next.label());
        if changed {
            self.persist_prefs();
        }
    }

    /// #5957: put a theme and colour-vision pair back as one (the Settings
    /// window's Cancel). The pair is checked as a whole, against the
    /// tokens of the theme to put back: one pick after the other, each
    /// pick's gate would see the other half not yet back and refuse a pair
    /// that was valid. False, with nothing set, when the pair no longer
    /// passes (its theme file went away or changed); the caller then puts
    /// back one by one, so each refusal is named.
    pub(super) fn restore_theme_pair(&mut self, theme: &ThemeRef, mode: ColorVision) -> bool {
        theme_files::install();
        if check_theme(theme).is_err() {
            return false;
        }
        let Ok((tokens, _)) = theme_files::resolve(&mut self.theme_cache, theme) else { return false };
        if colorvision::gate(mode, &tokens).is_some() {
            return false;
        }
        let mut changed = false;
        if theme_of(&self.session_prefs) != *theme {
            theme_set(&mut self.session_prefs, theme);
            changed = true;
        }
        if color_vision_of(&self.session_prefs) != mode {
            color_vision_set(&mut self.session_prefs, mode);
            changed = true;
        }
        if changed {
            self.persist_prefs();
        }
        true
    }

    /// #2428: spawn the once-per-day GitHub release check on native desktop startup.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start_update_check(&mut self, wake: crate::update_check::WakeFn) {
        if self.browser_build {
            return;
        }
        self.update_watcher.spawn_if_due(
            self.check_for_updates,
            self.last_update_check_utc,
            crate::build_info::VERSION,
            wake,
        );
    }

    /// #2428: non-blocking poll of the one-shot update check result.
    pub(crate) fn poll_update_check(&mut self) {
        let Some(outcome) = self.update_watcher.poll() else {
            return;
        };
        if let Some(ts) = outcome.checked_at_utc {
            self.last_update_check_utc = Some(ts);
            self.persist_prefs();
        }
        if self.check_for_updates {
            self.update_available = outcome.update;
        }
    }

    #[cfg(test)]
    pub(crate) fn install_update_rx_for_test(
        &mut self,
        rx: std::sync::mpsc::Receiver<crate::update_check::CheckOutcome>,
    ) {
        self.update_watcher.install_rx_for_test(rx);
    }
}

/// What the status line calls the session's theme: built-ins by name,
/// a file by path - the `post_label` law, one truth for what the screen
/// wears. (The switcher's row labels may read richer for a discovered
/// file; the reference is the law, the label is furniture.)
#[must_use]
pub fn theme_label(session: &SessionPrefs) -> String {
    match theme_of(session) {
        ThemeRef::Dark => "Dark".to_owned(),
        ThemeRef::Named(name) => titled(&name),
        ThemeRef::File(path) => path,
    }
}

/// #1876: the cadmpeg program of a native CAD import. The per-user file is
/// its one record: the converter reads it there (`cadmpeg::Settings::
/// from_prefs`), so the setter writes it there at once and keeps the
/// file's other keys. Desktop only: a browser cannot start a program.
#[cfg(not(target_arch = "wasm32"))]
impl State {
    /// The cadmpeg path that the preferences file states, if any.
    pub(crate) fn cadmpeg_path(&self) -> Option<String> {
        if let Some(held) = self.prefs_hold.cadmpeg() {
            return held.clone();
        }
        self.prefs_store.as_deref().and_then(|p| prefs::load(p).0.cadmpeg_path)
    }

    /// Keep `text` as the cadmpeg path; empty text clears it (an import
    /// then searches PATH). A path that the converter could not start is
    /// refused by name and changes nothing. True when the path was kept.
    pub(crate) fn set_cadmpeg_path(&mut self, text: &str) -> bool {
        if self.prefs_store.is_none() {
            self.refuse(ErrorScope::Setup, "cadmpeg path not kept: this session has no preferences file".into());
            return false;
        }
        let path = match checked_cadmpeg_path(text) {
            Ok(path) => path,
            Err(why) => {
                self.refuse(ErrorScope::Setup, format!("cadmpeg path not kept: {why}"));
                return false;
            }
        };
        // #5957: while the Settings window is open the path waits for Apply.
        if !self.prefs_hold.hold_cadmpeg(path.clone()) && self.write_cadmpeg_path(path.clone()).is_err() {
            return false;
        }
        *self.status = match path {
            Some(p) if self.prefs_hold.cadmpeg().is_some() => format!("cadmpeg path set: {p} (kept on Apply; an import uses it from then on)"),
            Some(p) => format!("cadmpeg path set: {p}"),
            None => "cadmpeg path cleared: an import searches PATH for cadmpeg".to_owned(),
        };
        true
    }

    /// Write `path` as the file's cadmpeg path; a refused write is named.
    pub(super) fn write_cadmpeg_path(&mut self, path: Option<String>) -> Result<(), String> {
        let Some(store) = self.prefs_store.clone() else { return Ok(()) };
        let (mut stated, _) = prefs::load(&store);
        stated.cadmpeg_path = path;
        prefs::save(&store, &stated).map_err(|why| {
            let why = format!("cadmpeg path not kept: {why}");
            self.refuse(ErrorScope::Setup, why.clone());
            why
        })
    }
}

/// The path that `text` states, checked as the converter checks it
/// (`cadmpeg::runnable`). The one stricter rule: the path must be absolute,
/// because the converter would read a relative path against the working
/// folder of each launch.
#[cfg(not(target_arch = "wasm32"))]
fn checked_cadmpeg_path(text: &str) -> Result<Option<String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let path = Path::new(text);
    if !path.is_absolute() {
        return Err(format!("the cadmpeg path must be absolute ({text})"));
    }
    if !camcraft_app::geometry::import::cadmpeg::runnable(path) {
        return Err(format!("{text} is not a program file"));
    }
    Ok(Some(text.to_owned()))
}
