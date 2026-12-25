//! #8476: a window over the scene owns the scene keys. While a library,
//! editor, guide, settings window or prompt is open, the keys that act on
//! the document behind it (Delete above all, also Copy, Paste, Generate,
//! Simulate and the bare view keys F, P and I) do not fire: the user looks
//! at the window, so a key must never change the document behind it unseen.
//! The File menu's keys (New, Open, Model, Save, Save As, Post, Quit) and
//! the history keys still fire, and the menus still reach every command.
//!
//! One rule for the class: a key is a scene key when its row in the command
//! table is outside the File menu and is not a history key.
//! The passive readers (G-code, Report, Tips, Keyboard shortcuts) hold no
//! selection of their own and leave the keys with the scene.
//! Provenance: our own keyboard law; no vendor material consulted.

use egui::InputState;

use super::table::{Menu, Row, TABLE};
use crate::state::State;

/// A window title and the test that says it is open.
pub(in crate::egui_app) type Holder = (&'static str, fn(&State) -> bool);

/// The windows that own the scene keys while open, by title.
pub(in crate::egui_app) const HOLDERS: [Holder; 14] = [
    ("Tool library", |s| s.tool_library.is_some()),
    ("Tool shape", |s| s.tool_shape_editor.is_some()),
    ("New tool", |s| s.guided_tool.is_some()),
    ("Fixture library", |s| s.fixture_lib.is_some()),
    ("Machine editor", |s| s.machine_editor.is_some()),
    ("Machines", |s| s.machines_pane.window.is_some()),
    ("Post", |s| s.post_dialog.is_some()),
    ("Post process", |s| s.post_window.is_some()),
    ("New setup", |s| s.setups_ui.guide.is_some()),
    ("Settings", |s| s.settings.open),
    ("Panel setups", |s| s.panel_setups_open),
    ("Unsaved changes", |s| s.unsaved_prompt.is_some()),
    ("DXF units", |s| s.dxf_units_prompt.is_some()),
    ("Machine mode", |s| s.mode_prompt.is_some()),
];

/// The open window that owns the scene keys; `None` leaves them with the scene.
/// The `HOLDERS` windows first, then the prompts the shell tracks in
/// `kit_prompt` (#8747): the STEP units and Overwrite prompts hold the scene
/// keys like a holder window, through `kit_prompt::top_prompt`.
pub(in crate::egui_app) fn window_on_top(state: &State) -> Option<&'static str> {
    HOLDERS
        .iter()
        .find(|(_, open)| open(state))
        .map(|(title, _)| *title)
        .or_else(|| crate::egui_app::kit_prompt::top_prompt(state))
}

/// A key that acts on the document: outside the File menu, not history.
pub(super) fn is_scene_key(r: &Row) -> bool {
    r.key.is_some_and(|k| !k.typing) && r.menu != Some(Menu::File)
}

/// Does a window on top hold the scene keys this frame? A scene key that it
/// held says so on the status line, so the press is never lost without a word.
pub(super) fn holds_scene_keys(i: &InputState, state: &mut State, typing: bool) -> bool {
    let Some(title) = window_on_top(state) else {
        return false;
    };
    let held = TABLE
        .iter()
        .filter(|r| is_scene_key(r))
        .filter_map(|r| r.key)
        .find(|k| k.fires(i, typing));
    if let Some(k) = held {
        let held = format!("{} did nothing: the {title} window is open.", k.hint());
        *state.status = format!("{held} Close it to act on the document.");
    }
    true
}
