//! The layout of `prefs.json` (issue #877): the serde types that
//! `prefs.rs` reads and writes. `OnDisk` holds one optional key for each
//! preference. `ThemeOnDisk` spells the theme as a built-in name or a file
//! path. Split from `prefs.rs` along the domain seam for the 400-line law
//! (#7947).
//!
//! Provenance: our own design, specced from issue #877.

use serde::{Deserialize, Serialize};

use crate::prefs_library::LibraryDisk;
use crate::prefs_wheel::WheelPrefs;

/// The theme as the file spells it: a built-in name or a path, never one
/// string standing for both (the old project file's `ThemeDto` shape).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThemeOnDisk {
    Named(String),
    File(String),
}

/// The file layout. Unknown keys are ignored so a newer build's file
/// still reads; an absent key is that preference's default.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OnDisk {
    pub(crate) format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) theme: Option<ThemeOnDisk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color_vision: Option<String>,
    /// #889: written only when false (holders left out of an import).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) import_tool_holders: Option<bool>,
    /// #1945: written only when true (offline-only AI chat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ai_offline_only: Option<bool>,
    /// #1873: written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cadmpeg_path: Option<String>,
    /// #5396: written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) component_library_dir: Option<String>,
    /// #2428: written only when false (update checks default to on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) check_for_updates: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) show_start_tip: Option<bool>,
    /// #7552: written only when false (reopen last project defaults to on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reopen_last_project: Option<bool>,
    /// #2428: written only when set (epoch seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_update_check_utc: Option<serde_json::Value>,
    /// #3812: written only when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) external_mcp_servers: Option<serde_json::Value>,
    /// #5892: written only when the person changed the toolbar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) viewport_toolbar: Option<Vec<String>>,
    /// #7549: written only when the person chose a mouse mapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mouse_mapping: Option<String>,
    #[serde(default, skip_serializing_if = "WheelPrefs::is_default")]
    pub(crate) wheel: WheelPrefs,
    /// #6721: written only when true (regenerate after a linked change).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) regenerate_linked_models: Option<bool>,
    /// #6570: the libraries' marks; each key is written only when it holds one.
    #[serde(flatten)]
    pub(crate) library: LibraryDisk,
    /// #7382: written only when true (the v2 path planner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) debug_v2_paths: Option<bool>,
    /// #7534: written only when true (the operation graph pane).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) debug_op_graph: Option<bool>,
    /// #853 Part 2: the interface language tag (`en`, `zh-CN` ...).
    /// Written only when pinned; absent reads as "follow system".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
    /// #853 Part 2: written only when true (a deliberate language pick).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) language_pinned: Option<bool>,
    /// #6717: written only when false (the 3D mouse is on by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) space_mouse_enabled: Option<bool>,
    /// #6717: written only when false (roll is on by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) space_mouse_roll: Option<bool>,
    /// #6717: written only when it is not the default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) space_mouse_speed: Option<f32>,
    /// #6717: written only when the inversions differ from
    /// `DEFAULT_SPACE_MOUSE_INVERT`, as a list (including all-off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) space_mouse_invert: Option<Vec<bool>>,
}
