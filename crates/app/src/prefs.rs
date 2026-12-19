//! View preferences (issue #877): the theme and the colour-vision mode
//! belong to the person at the screen, not to the part, so they are
//! kept per user in the OS config folder beside the recent-files list
//! and survive restarts; no project file carries them.
//!
//! #6893: in a running session the two values live in [`SessionPrefs`],
//! which the window owns beside its document and the shell reads every
//! frame - never in a document world, so New and Open cannot touch them.
//! This module reads and writes the file. A missing file is a quiet default start; an
//! unreadable or corrupt one, or a value this build does not know, is a
//! default start too, with the reason returned for the status line -
//! never a crash. A theme FILE reference is kept as written even when
//! the file is gone (a network drive may come back): the shell refuses
//! it by name at draw and keeps the current look, as before.
//!
//! #889 adds the Tool library page's "Import tool holders" choice: the
//! person's habit for their own machine, not the part's, so it is kept
//! here too (written only when off; absent reads as on).
//!
//! #1945 adds the AI Chat's "Offline only" switch: the person's policy
//! for their own machine, kept here (written only when on). API keys are
//! never kept here - they live in the OS keychain or the environment
//! (`app::ai::secret`), and this file has no field that could hold one.
//!
//! #1873 adds the optional path of the external `cadmpeg` program that
//! converts native CAD files to STEP: where a program is installed is a
//! fact of this machine, not of the part (written only when set).
//!
//! #6721 adds "Regenerate toolpaths when a linked model changes": the
//! person's habit at their own desk, not the part's (written only when on;
//! absent reads as off, and an older build ignores the key).
//!
//! #7382 adds "DEBUGGING V2 PATHS": this person's choice of the path
//! kernel (v2) in place of the old planners (v1) at this desk, never the
//! part's (written only when on; absent reads as off = v1).
//!
//! #3812 adds the external MCP servers (`prefs_mcp`): the programs that
//! this person lets CamCraft start (written only when there is one).
//!
//! #6717 adds the 3D mouse (3Dconnexion SpaceMouse) choices: on/off,
//! overall speed and per-axis invert (`prefs_spacemouse`; written only
//! away from their defaults, absent reads as on, 1 and no invert).
//!
//! Provenance: our own design, specced from issue #877; the folder and
//! the atomic write are `app::recent`'s (#662).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::schema::{ColorVision, ThemeRef};

// #6717: the 3D mouse keys of the file, split out (the repo's sibling-file
// convention: `#[path]`, as `state_settings.rs` does).
#[path = "prefs_spacemouse.rs"]
mod prefs_spacemouse;

/// The preferences file's name inside the config folder.
pub const FILE_NAME: &str = "prefs.json";
/// The format tag the file carries; any other tag is refused.
pub const FORMAT: &str = "camcraft-prefs/1";

/// The theme and colour vision in force for this session (#6893): the
/// window owns one, outside every document world. The commands
/// `theme_set` / `color_vision_set` change it; a file load fills it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionPrefs {
    pub theme: ThemeRef,
    pub color_vision: ColorVision,
}

/// What the user chose for the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewPrefs {
    pub theme: ThemeRef,
    pub color_vision: ColorVision,
    /// #889: the tool library import leaves the file's holder bodies
    /// out (the page's "Import tool holders" unticked). `false` = take them.
    pub skip_tool_holders: bool,
    /// #1945: the AI Chat reaches loopback model runtimes only.
    pub ai_offline_only: bool,
    /// #1873: where the `cadmpeg` program is, when it is not on `PATH`.
    /// `None` searches `PATH`.
    pub cadmpeg_path: Option<String>,
    /// #5396: the folder that holds the tool library's My library file.
    /// `None` is the default folder of this system.
    pub component_library_dir: Option<String>,
    /// #2428: check GitHub for a newer release at startup (at most once/day).
    pub check_for_updates: bool,
    /// #3030: show the optional tip on the start page (not in a project).
    pub show_start_tip: bool,
    /// #2428: UTC Unix timestamp (seconds) of the last startup update check.
    pub last_update_check_utc: Option<u64>,
    /// #3812: external MCP servers; each is off until the person enables it.
    pub external_mcp_servers: Vec<ExternalMcpServer>,
    /// #3812: `externalMcpServers` as the file states it, refused entries
    /// included. While `external_mcp_servers` is what this value reads as,
    /// a save writes this value back: a save never removes text of the key
    /// that the app did not change. `None`: the file has no such key.
    pub external_mcp_servers_stated: Option<serde_json::Value>,
    /// #5892: the buttons of the floating viewport toolbar, in order, by
    /// command-table id. `None`: the default set (the UI crate owns it), so
    /// a person who never customised the bar follows later default sets.
    pub viewport_toolbar: Option<Vec<String>>,
    /// #7549: the mouse mapping's id, as the UI crate names them. `None`:
    /// the default mapping. The UI crate checks the id when it reads it.
    pub mouse_mapping: Option<String>,
    /// #6721: after a linked model's file changes and is imported again,
    /// regenerate the operations that the update left Stale. Off by default.
    pub regenerate_linked: bool,
    /// #7382: "DEBUGGING V2 PATHS" - the path kernel (v2) plans the
    /// phase-1 kinds in place of the old planners (v1). Off by default.
    pub debug_v2_paths: bool,
    /// #6717: a 3D mouse moves the 3D view; on by default.
    pub space_mouse_enabled: bool,
    /// #6717: overall 3D mouse speed, 0.1 to 5; `1.0` is the default.
    pub space_mouse_speed: f32,
    /// #6717: invert each of the six cap axes (X, Y, Z, Rx, Ry, Rz).
    pub space_mouse_invert: [bool; 6],
}

impl Default for ViewPrefs {
    fn default() -> Self {
        Self {
            theme: ThemeRef::Dark,
            color_vision: ColorVision::Off,
            skip_tool_holders: false,
            ai_offline_only: false,
            cadmpeg_path: None,
            component_library_dir: None,
            check_for_updates: true,
            show_start_tip: true,
            last_update_check_utc: None,
            external_mcp_servers: Vec::new(),
            external_mcp_servers_stated: None,
            viewport_toolbar: None,
            mouse_mapping: None,
            regenerate_linked: false,
            debug_v2_paths: false,
            space_mouse_enabled: true,
            space_mouse_speed: 1.0,
            space_mouse_invert: [false; 6],
        }
    }
}

/// The theme as the file spells it: a built-in name or a path, never one
/// string standing for both (the old project file's `ThemeDto` shape).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ThemeOnDisk {
    Named(String),
    File(String),
}

/// The file layout. Unknown keys are ignored so a newer build's file
/// still reads; an absent key is that preference's default.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnDisk {
    format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    theme: Option<ThemeOnDisk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color_vision: Option<String>,
    /// #889: written only when false (holders left out of an import).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    import_tool_holders: Option<bool>,
    /// #1945: written only when true (offline-only AI chat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ai_offline_only: Option<bool>,
    /// #1873: written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cadmpeg_path: Option<String>,
    /// #5396: written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    component_library_dir: Option<String>,
    /// #2428: written only when false (update checks default to on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_for_updates: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show_start_tip: Option<bool>,
    /// #2428: written only when set (epoch seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_update_check_utc: Option<serde_json::Value>,
    /// #3812: written only when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    external_mcp_servers: Option<serde_json::Value>,
    /// #5892: written only when the person changed the toolbar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    viewport_toolbar: Option<Vec<String>>,
    /// #7549: written only when the person chose a mouse mapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mouse_mapping: Option<String>,
    /// #6721: written only when true (regenerate after a linked change).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    regenerate_linked_models: Option<bool>,
    /// #7382: written only when true (the v2 path planner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    debug_v2_paths: Option<bool>,
    /// #6717: written only when false (the 3D mouse is on by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    space_mouse_enabled: Option<bool>,
    /// #6717: written only when it is not the default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    space_mouse_speed: Option<f32>,
    /// #6717: written only when an axis is inverted, as a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    space_mouse_invert: Option<Vec<bool>>,
}

fn vision_word(c: ColorVision) -> &'static str {
    match c {
        ColorVision::Off => "off",
        ColorVision::Protan => "protan",
        ColorVision::Deutan => "deutan",
        ColorVision::Tritan => "tritan",
    }
}

impl ViewPrefs {
    /// The file text: our own `camcraft-prefs/1` JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let theme = match &self.theme {
            ThemeRef::Dark => None,
            ThemeRef::Named(n) => Some(ThemeOnDisk::Named(n.clone())),
            ThemeRef::File(p) => Some(ThemeOnDisk::File(p.clone())),
        };
        let color_vision =
            (self.color_vision != ColorVision::Off).then(|| vision_word(self.color_vision).to_owned());
        let skip_tool_holders = self.skip_tool_holders;
        let import_tool_holders = skip_tool_holders.then_some(false);
        let ai_offline_only = self.ai_offline_only.then_some(true);
        let cadmpeg_path = self.cadmpeg_path.clone();
        let check_for_updates = (!self.check_for_updates).then_some(false);
        let last_update_check_utc = self.last_update_check_utc.map(serde_json::Value::from);
        // #6717: the 3D mouse keys, each written only away from its default.
        let (space_mouse_enabled, space_mouse_speed, space_mouse_invert) =
            prefs_spacemouse::to_disk(self.space_mouse_enabled, self.space_mouse_speed, &self.space_mouse_invert);
        let disk = OnDisk {
            format: FORMAT.to_owned(),
            theme,
            color_vision,
            import_tool_holders,
            ai_offline_only,
            cadmpeg_path,
            component_library_dir: self.component_library_dir.clone(),
            check_for_updates,
            show_start_tip: (!self.show_start_tip).then_some(false),
            last_update_check_utc,
            external_mcp_servers: crate::prefs_mcp::to_value(
                &self.external_mcp_servers,
                self.external_mcp_servers_stated.as_ref(),
            ),
            viewport_toolbar: self.viewport_toolbar.clone(),
            mouse_mapping: self.mouse_mapping.clone(),
            regenerate_linked_models: self.regenerate_linked.then_some(true),
            debug_v2_paths: self.debug_v2_paths.then_some(true),
            space_mouse_enabled,
            space_mouse_speed,
            space_mouse_invert,
        };
        serde_json::to_string_pretty(&disk).unwrap_or_else(|e| {
            tracing::warn!("preferences not serialised: {e}");
            String::new()
        })
    }

    /// Read the file text. A wrong format tag or broken JSON refuses the
    /// whole file; a theme name or colour-vision word this build does not
    /// know falls back to that preference's default, named in the notes.
    pub fn from_json(text: &str) -> Result<(Self, Vec<String>), String> {
        let disk: OnDisk = serde_json::from_str(text).map_err(|e| format!("not a preferences file ({e})"))?;
        if disk.format != FORMAT {
            return Err(format!("format '{}' is not {FORMAT}", disk.format));
        }
        let mut notes = Vec::new();
        let theme = match disk.theme {
            None => ThemeRef::Dark,
            Some(ThemeOnDisk::File(p)) => ThemeRef::File(p),
            Some(ThemeOnDisk::Named(n)) if n == "dark" => ThemeRef::Dark,
            Some(ThemeOnDisk::Named(n)) if crate::commands::theme::is_builtin(&n) => {
                ThemeRef::Named(n)
            }
            Some(ThemeOnDisk::Named(n)) => {
                notes.push(format!("theme '{n}' is not a built-in - using dark"));
                ThemeRef::Dark
            }
        };
        let color_vision = match disk.color_vision.as_deref() {
            None => ColorVision::Off,
            Some(w) => match ColorVision::ALL.into_iter().find(|c| vision_word(*c) == w) {
                Some(c) => c,
                None => {
                    notes.push(format!("colour-vision mode '{w}' is not known - using off"));
                    ColorVision::Off
                }
            },
        };
        let skip_tool_holders = disk.import_tool_holders == Some(false);
        let ai_offline_only = disk.ai_offline_only == Some(true);
        // #1873: a blank path is "not set", never a program named "".
        let cadmpeg_path = disk.cadmpeg_path.filter(|p| !p.trim().is_empty());
        let component_library_dir = disk.component_library_dir.filter(|p| !p.trim().is_empty());
        // #5396: a relative folder would resolve against the working directory.
        let component_library_dir = match component_library_dir {
            Some(p) if !std::path::Path::new(&p).is_absolute() => {
                notes.push(format!("componentLibraryDir '{p}' is not an absolute folder - using the default"));
                None
            }
            other => other,
        };
        let check_for_updates = disk.check_for_updates != Some(false);
        let last_update_check_utc = match disk.last_update_check_utc {
            None | Some(serde_json::Value::Null) => None,
            Some(v) => match v.as_u64() {
                Some(ts) => Some(ts),
                None => {
                    notes.push(String::from("lastUpdateCheckUtc is not a UTC epoch integer - ignored"));
                    None
                }
            },
        };
        let external_mcp_servers_stated = disk.external_mcp_servers.filter(|v| !v.is_null());
        let external_mcp_servers = crate::prefs_mcp::from_value(external_mcp_servers_stated.clone(), &mut notes);
        // #6717: a bad 3D mouse value falls back to its default, named.
        let (space_mouse_enabled, space_mouse_speed, space_mouse_invert) = prefs_spacemouse::from_disk(
            disk.space_mouse_enabled,
            disk.space_mouse_speed,
            disk.space_mouse_invert,
            &mut notes,
        );
        Ok((
            Self {
                theme,
                color_vision,
                skip_tool_holders,
                ai_offline_only,
                cadmpeg_path,
                component_library_dir,
                check_for_updates,
                show_start_tip: disk.show_start_tip != Some(false),
                last_update_check_utc,
                external_mcp_servers,
                external_mcp_servers_stated,
                viewport_toolbar: disk.viewport_toolbar,
                mouse_mapping: disk.mouse_mapping.filter(|id| !id.trim().is_empty()),
                regenerate_linked: disk.regenerate_linked_models == Some(true),
                debug_v2_paths: disk.debug_v2_paths == Some(true),
                space_mouse_enabled,
                space_mouse_speed,
                space_mouse_invert,
            },
            notes,
        ))
    }
}

/// This process's preferences file, if a config folder resolves.
#[must_use]
pub fn store_path() -> Option<PathBuf> {
    crate::recent::config_dir_for(std::env::consts::OS, |k| std::env::var_os(k)).map(|d| d.join(FILE_NAME))
}

/// Read the preferences file. No file yet is a quiet default start; an
/// unreadable or corrupt one is a default start with the reason logged
/// and returned, and a known-bad value keeps the rest of the file.
pub fn load(path: &Path) -> (ViewPrefs, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (ViewPrefs::default(), None),
        Err(e) => {
            let why = format!("preferences not read ({}): {e} - using the defaults", path.display());
            tracing::warn!("{why}");
            return (ViewPrefs::default(), Some(why));
        }
    };
    match ViewPrefs::from_json(&text) {
        Ok((p, notes)) if notes.is_empty() => (p, None),
        Ok((p, notes)) => {
            let why = format!("preferences ({}): {}", path.display(), notes.join("; "));
            tracing::warn!("{why}");
            (p, Some(why))
        }
        Err(e) => {
            let why = format!("preferences ignored ({}): {e} - using the defaults", path.display());
            tracing::warn!("{why}");
            (ViewPrefs::default(), Some(why))
        }
    }
}

/// Write the preferences file atomically (temp file, then rename): a
/// crash mid-write leaves the previous file whole. A refusal is logged
/// here and returned.
pub fn save(path: &Path, prefs: &ViewPrefs) -> Result<(), String> {
    crate::machine::store::write_atomic(path, &prefs.to_json()).map_err(|e| {
        let why = e.to_string();
        tracing::warn!("preferences {why} ({})", path.display());
        why
    })
}

pub use crate::prefs_mcp::ExternalMcpServer;
pub use crate::prefs_setups::{
    PanelSetups, SETUP_NAME_MAX, SETUPS_FILE_NAME, SETUPS_FORMAT, SavedSetup, load_setups,
    save_setups, setup_name, setups_path,
};
