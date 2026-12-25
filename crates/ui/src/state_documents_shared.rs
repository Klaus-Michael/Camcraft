//! Application-global state transfer and transient cleanup for parked
//! documents (#7030). Document values remain in their own `State`.
//! Provenance: CamCraft's own field transfer and transient-state rules.

use super::State;

impl State {
    pub(super) fn swap_application(&mut self, other: &mut Self) {
        macro_rules! swap {
            ($($field:ident),* $(,)?) => {
                $(std::mem::swap(&mut self.$field, &mut other.$field);)*
            };
        }
        swap!(
            browser_build,
            spindle_as_vc,
            tool_search,
            tool_import_mode,
            viewport_rect,
            ground_rect,
            view_cut,
            show_gizmo_names,
            line_width,
            antialias,
            ui_scale,
            samples_offered,
            display,
            ground_shadow,
            ambient_occlusion,
            show_grid,
            debug_info_open,
            report_open,
            report_title,
            frame_rate,
            gpu_line,
            mouse_mapping,
            custom_titlebar,
            home_page,
            tips_open,
            shortcuts_open,
            show_start_tip,
            recent,
            recent_store,
            view_store,
            prefs_store,
            session_prefs,
            prefs_save_failure,
            import_tool_holders,
            check_for_updates,
            regenerate_linked,
            debug_v2_paths,
            viewport_toolbar,
            last_update_check_utc,
            update_available,
            settings,
            prefs_hold,
            update_watcher,
            panels_open,
            layout_request,
            panel_setups,
            panel_setups_store,
            panel_setups_open,
            setup_name_draft,
            panel_setup_ask,
            picker_in_click,
            mcp,
            ui_link,
            request_quit,
            fixture_lib,
            fixture_lib_dir,
            component_lib,
            machines_pane,
            theme_cache,
            theme_paths,
            theme_key,
        );
        std::mem::swap(&mut self.ribbon_view.folded, &mut other.ribbon_view.folded);
        self.ai_chat.swap_application(&mut other.ai_chat);
        std::mem::swap(&mut self.layer_play.cutter, &mut other.layer_play.cutter);
        std::mem::swap(
            &mut self.gen_jobs.background,
            &mut other.gen_jobs.background,
        );
        std::mem::swap(
            &mut self.post_jobs.background,
            &mut other.post_jobs.background,
        );
    }

    pub(super) fn clear_switch_ephemera(&mut self) {
        self.drag = None;
        self.touch_navigation = false;
        self.trackpad_navigation = false;
        self.pick_box = None;
        self.hover = None;
        self.hover_mesh = None;
        self.viewport_hot = false;
        self.body_drag = None;
        self.body_turn = None;
        self.display_menu_open = false;
        self.look_at_armed = false;
        self.look_at_plane_armed = false;
        self.ribbon_more = None;
        self.ribbon_view_open = false;
        self.ribbon_theme_open = false;
        self.ribbon_recent_open = None;
        self.tree_menu = None;
        self.geo_hover = None;
        self.geo_hover_drawn = None;
        self.geo_row_marked.clear();
        self.layout_request = None;
    }
}
