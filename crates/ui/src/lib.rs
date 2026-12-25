//! CamCraft UI shell (clean-room): winit + egui (docked panels) + wgpu viewport.
//!
//! Layering (AGENTS.md): ui -> app -> flecs. This crate renders and routes
//! input; every persistent world change goes through `camcraft_app::commands`.
//! The imgui stack that lived here until M1.4.2 M-g is retired: `egui_app`
//! is the shell, `interact` and `state` the shared law underneath it.

// #31: on wasm32 the browser shell (`egui_app::shell_web`) draws the shared
// frame, but 17 helpers only the native window, the adapter-by-adapter
// bring-up and the headless proof reach (gpu_select, gpu's backend mask,
// world::seed, the recent-files read) are left without a caller there.
// Native builds keep the dead-code lint; gating those helpers one by one
// is owed on #31, after which this line goes.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

// First, so every module below sees its macros (`diag_warn!`, `diag_info!`).
#[macro_use]
pub mod diag;
pub mod status_reasons;
pub mod status_text;
pub mod display_mode;
pub mod display_quality;
pub mod draw_list;
pub mod ground_shadow;
pub(crate) mod look_at;
pub(crate) mod look_at_plane;
pub mod occlusion;
pub(crate) mod shade_cache;
pub mod shade_pass;

pub mod cli_options;
#[cfg(test)]
mod cli_options_tests;
pub mod launch_file;
pub mod reopen;
#[cfg(test)]
mod reopen_tests;
pub(crate) mod model_files;
pub mod model_link_watch;
#[cfg(test)]
mod model_link_tests;
#[cfg(test)]
mod launch_file_tests;
#[cfg(test)]
mod law_floor_stock_tests;

pub mod actions;
pub mod program_readout;
pub(crate) mod regenerate_actions;
pub mod play_precalc;
pub mod play_layer;
pub mod align_pick_viz;
pub mod avoid_viz;
pub(crate) mod machine_modes;
pub(crate) mod ribbon_tabs;
mod axis_note;
mod build_info;
pub mod boundary_draft;
pub mod box_pick;
mod state_geometry_pick;
mod pick_overlap;
pub mod browser_files;
pub mod boundary_viz;
pub(crate) mod chamfer_side_viz;
pub mod slot_manual_viz;
pub mod plate_viz;
pub mod boundary_summary;
pub mod edge_pick;
pub(crate) mod body_extent;
pub(crate) mod frame_cache;
pub(crate) mod geo_chip_cache;
pub(crate) mod pick_highlight;
pub(crate) mod pick_highlight_mesh;
pub mod pick_ink;
pub mod feature_click;
pub mod egui_app;
pub mod feedback;
pub mod gen_worker;
pub mod gen_batch;
pub(crate) mod hidden_poll;
#[cfg(test)]
mod hidden_poll_tests;
pub mod operation_state;
pub mod issues_view;
pub mod op_groups;
pub mod file_dialog;
pub mod file_pick;
pub mod frame_cost;
pub mod frame_memo;
pub mod incoming_view;
// #8438: the stock-corner read, once per change of its inputs.
pub mod stock_corner_cache;
pub mod headless_gpu;
#[cfg(not(target_arch = "wasm32"))]
mod headless_open;
pub mod interact;
mod interact_heights;
mod state_history;
mod selection_undo;
mod state_selection;
mod state_delete; // #5860
mod state_closed_document;
pub(crate) mod sketch_overlay;
mod height_display;
mod height_marks;
mod height_memo;
mod radial_cylinder;
mod radial_view;
#[cfg(test)]
mod radial_view_fixture;
pub mod locate_pick;
pub mod model_align_pick;
pub(crate) mod pick_collectors;
pub mod move_drag;
pub(crate) mod transform_target;
pub mod turn_drag;
pub mod machined;
pub(crate) mod sim_readout;
pub(crate) mod play_setup; // #8304: the view shows the setup that plays
// #4266: the playhead's work turn as the display reads it - membership
// and the one shared transform.
pub(crate) mod work_turn;
mod setup_display;
mod off_stock_memo;
mod sketch_chip_memo;
mod sketch_memo;
mod floor;
mod gizmo_label;
mod work_envelope;
mod machine_view;
mod operator_side;
pub mod view_frame;
pub mod mcp_host;
pub mod mcp_generate;
pub mod operations;
mod warning_fold;
pub mod update_check;
pub mod path_lines;
// #2261: the filled direction arrows of a cached path.
mod path_arrows;
pub(crate) mod path_overlay;
// #6441: the stale-path read behind the heights key's label.
mod path_stale;
pub mod overlay_parts;
pub mod pick_line_memo;
pub(crate) mod refusal_ghost;
pub(crate) mod region_plane;
pub mod post_file;
pub mod post_job;
pub mod plane_pick;
pub mod pick_words;
pub mod axis_pick;
pub mod cylinder_pick;
pub mod origin_pick;
// #5176: the viewport Measure tool's picks and readings.
pub mod measure_pick;
pub mod points_pick;
pub mod start_exit_pick;
// #6098: the Geometry tab's hole pick (one hole in or out of the list).
pub mod hole_pick;
// #5319: the sheet profiles' tab pick, and the op-page picks' armed flags.
pub mod sheet_tab_pick;
pub mod op_picks;
// #6099: modifier-click toggle and Select-all for geometry picks.
pub mod geo_pick_toggle;
pub mod wire_sync_pick;
// #6918: the Tilted plane group's face pick.
pub mod tilt_face_pick;
pub mod wcs_pick;
pub mod shortcut_keys;
pub mod state;
pub mod theme_dir;
pub mod trace;
pub mod unsaved;
// #3608: a Save over a project file that changed after the open asks first.
pub mod save_guard;
#[cfg(test)]
mod save_guard_tests;
pub mod vertex_pick;
pub mod viewport;
pub mod wcs_circle_pick;
// #7665: the Z level follows the compass cell that placed the origin.
pub(crate) mod wcs_anchor_z;
#[cfg(test)]
mod wcs_anchor_z_tests;

#[cfg(test)]
mod file_pick_tests;
#[cfg(test)]
mod step_units_tests;
#[cfg(test)]
mod import_frame_tests;
#[cfg(test)]
mod law_tests;
#[cfg(test)]
mod ortho_pick_tests;
#[cfg(test)]
mod refusal_focus_tests;
#[cfg(test)]
mod detect_holes_note_tests;
#[cfg(test)]
mod hole_groups_tests;
#[cfg(test)]
mod refusal_ghost_tests;
#[cfg(test)]
mod helix_view_tests;
#[cfg(test)]
mod field_view_tests;
#[cfg(test)]
mod play_precalc_tests;
#[cfg(test)]
mod sim_readout_tests;
#[cfg(test)]
mod play_layer_tests;
#[cfg(test)]
mod machined_tests;
#[cfg(test)]
mod play_bench_tests;
#[cfg(test)]
mod vertex_pick_tests;
#[cfg(test)]
mod centre_pick_tests;
#[cfg(test)]
mod setup_chip_tests;
#[cfg(test)]
mod pockets_tests;
#[cfg(test)]
mod gizmo_label_tests;
#[cfg(test)]
mod wcs_gizmo_tests;
#[cfg(test)]
mod move_drag_tests;
#[cfg(test)]
mod move_drag_group_tests;
#[cfg(test)]
mod turn_drag_tests;
#[cfg(test)]
mod axis_note_tests;

/// Entry point used by `main.rs`; returns the process exit code. The egui
/// shell is the shell: `--headless` runs its no-window proof, anything else
/// opens the window. `--ui egui` still selects it (the M1.4.2 migration
/// flag); `--ui <anything else>` refuses by name - the imgui stack retired
/// at M-g and there is nothing left to select.
/// Provenance: our own shell, specced from public CAM workflow conventions.
pub fn run(args: &[String]) -> i32 {
    // #2082: help, version and unknown options are settled before any
    // window, GPU device or server is made.
    match cli_options::parse(args) {
        Ok(cli_options::Parsed::Help) => {
            diag::info(&cli_options::help_text());
            return 0;
        }
        Ok(cli_options::Parsed::Version) => {
            diag::info(&cli_options::version_text());
            return 0;
        }
        Ok(cli_options::Parsed::Run) => {}
        Err(err) => {
            diag_warn!("{err}");
            return 2;
        }
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        // Both `--ui value` and `--ui=value` give the same result.
        let value = if a == "--ui" {
            Some(it.next().map(String::as_str))
        } else {
            a.strip_prefix("--ui=").map(Some)
        };
        if let Some(value) = value {
            match value {
                None | Some("") => {
                    diag_warn!("--ui needs a value: egui is the only shell (imgui retired at M1.4.2 M-g)");
                    return 2;
                }
                Some("egui") => {}
                Some(other) => {
                    diag_warn!("unknown --ui {other}: the imgui stack retired at M1.4.2 M-g; egui is the only shell");
                    return 2;
                }
            }
        }
    }
    egui_app::run(args)
}
