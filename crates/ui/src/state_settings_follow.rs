//! #5957: Cancel takes back only what the Settings window changed; a
//! setting changed from outside the window (a shortcut, a menu) moves the
//! window's base along. Split from `state_settings.rs` (#6721) to keep it
//! under the 400-line rule.
//! Provenance: our own code, moved unchanged.

use super::SettingValues;

/// Move each setting of `base` that changed between `seen` and `now`.
pub(super) fn follow(base: &mut SettingValues, seen: &SettingValues, now: &SettingValues) {
    macro_rules! moved {
        ($($field:ident),*) => {$(
            if now.$field != seen.$field {
                base.$field.clone_from(&now.$field);
            }
        )*};
    }
    moved!(
        theme, color_vision, ui_scale, line_width, antialias, ground_shadow, ambient_occlusion, show_gizmo_names,
        import_tool_holders, ai_offline_only, check_for_updates, reopen_last_project, regenerate_linked, debug_v2_paths,
        debug_op_graph, viewport_toolbar, mouse_mapping, wheel, language,
        space_mouse_enabled, space_mouse_speed, space_mouse_invert, space_mouse_roll, cadmpeg
    );
}
