//! Cancel's put-back of every setting of the Settings window (#5957).
//! Split from `state_settings.rs` to keep it under the 400-line rule.
//! Provenance: our own code, moved unchanged.

use camcraft_app::commands::{color_vision_of, theme_of};

use super::super::State;
use super::SettingsSnapshot;

/// Put every setting of the window back as `snapshot` holds it, and
/// note a file write only for a file whose values changed (Cancel of
/// an unchanged window writes nothing). A theme or colour-vision mode
/// that no longer passes its check (its file went away) cannot come
/// back: that is named in the Issues card, the current one stays, and
/// the rest goes back, so the window still closes.
impl State {
    pub(super) fn restore_settings(&mut self, snapshot: &SettingsSnapshot) {
        let base = self.prefs_hold.base.clone();
        let s = base.as_ref().unwrap_or(&snapshot.values);
        let now = self.setting_values();
        let mut failed = Vec::new();
        // The pair goes back as one: it was valid when the window opened.
        // Only a pair that no longer passes goes back one by one.
        let look_changed = now.theme != s.theme || now.color_vision != s.color_vision;
        if look_changed && !self.restore_theme_pair(&s.theme, s.color_vision) {
            if now.theme != s.theme {
                self.select_theme(s.theme.clone());
                if theme_of(&self.session_prefs) != s.theme {
                    failed.push("colour theme");
                }
            }
            if now.color_vision != s.color_vision {
                self.select_color_vision(s.color_vision);
                if color_vision_of(&self.session_prefs) != s.color_vision {
                    failed.push("colour vision");
                }
            }
        }
        let view = |v: &super::SettingValues| {
            (v.ui_scale, v.line_width, v.antialias, v.ground_shadow, v.ambient_occlusion, v.show_gizmo_names)
        };
        let prefs = |v: &super::SettingValues| {
            let flags = (
                v.import_tool_holders,
                v.ai_offline_only,
                v.check_for_updates,
                v.reopen_last_project,
                v.regenerate_linked,
                v.debug_v2_paths,
                v.debug_op_graph,
            );
            (
                flags,
                v.viewport_toolbar.clone(),
                v.mouse_mapping.clone(),
                v.wheel.clone(),
                v.language,
                v.language_pinned,
                (v.space_mouse_enabled, v.space_mouse_roll, v.space_mouse_speed, v.space_mouse_invert),
            )
        };
        let (view_changed, prefs_changed) = (view(&now) != view(s), prefs(&now) != prefs(s));
        self.ui_scale = s.ui_scale;
        self.line_width = s.line_width;
        self.antialias = s.antialias;
        self.ground_shadow = s.ground_shadow;
        self.ambient_occlusion = s.ambient_occlusion;
        self.show_gizmo_names = s.show_gizmo_names;
        self.import_tool_holders = s.import_tool_holders;
        self.ai_chat.offline_only = s.ai_offline_only;
        self.check_for_updates = s.check_for_updates;
        self.reopen_last_project = s.reopen_last_project;
        self.regenerate_linked = s.regenerate_linked;
        self.debug_v2_paths = s.debug_v2_paths;
        self.debug_op_graph = s.debug_op_graph;
        self.sync_planner_choice();
        if self.update_available.is_none() {
            self.update_available.clone_from(&snapshot.update_notice);
        }
        self.viewport_toolbar.clone_from(&s.viewport_toolbar);
        self.mouse_mapping.clone_from(&s.mouse_mapping);
        self.space_mouse_enabled = s.space_mouse_enabled;
        self.space_mouse_roll = s.space_mouse_roll;
        self.space_mouse_speed = s.space_mouse_speed;
        self.space_mouse_invert = s.space_mouse_invert;
        self.wheel.clone_from(&s.wheel);
        self.language = s.language;
        // #853 Part 2, review delta SHOULD-FIX: Cancel puts the pin flag
        // back with the language, so a cancelled pick cannot leave
        // `(None, true)` behind for the save rule to read as a stated tag.
        self.language_pinned = s.language_pinned;
        if let Some(l) = self.language {
            camcraft_i18n::set_lang(l);
        } else {
            // Back to "follow the system locale": the picked language does
            // not survive a Cancel from an unpinned start.
            camcraft_i18n::init_from_env();
        }
        self.prefs_hold.cadmpeg.clone_from(&s.cadmpeg);
        self.restore_cadmpeg_file(snapshot);
        if prefs_changed {
            self.persist_prefs();
        }
        if view_changed {
            self.persist_view();
        }
        if !failed.is_empty() {
            let why = format!("settings put back without the {}: it no longer passes its check", failed.join(" and the "));
            self.refuse(super::super::ErrorScope::Setup, why);
        }
    }
}
