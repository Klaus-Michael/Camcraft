//! Test root: the test files i..l of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../import.rs"]
mod f0_import;
#[path = "../import_bytes.rs"]
mod f0_import_bytes;
#[path = "../import_dwg.rs"]
mod f0_import_dwg;
#[path = "../import_outward.rs"]
mod f0_import_outward;
#[path = "../import_solidcraft.rs"]
mod f0_import_solidcraft;
#[path = "../import_step_doubly_curved.rs"]
mod f0_import_step_doubly_curved;
#[path = "../import_step_edge_gap.rs"]
mod f0_import_step_edge_gap;
#[path = "../import_step_outward.rs"]
mod f0_import_step_outward;
#[path = "../import_step_q02_mold.rs"]
mod f0_import_step_q02_mold;
#[path = "../import_step_spline_pole.rs"]
mod f0_import_step_spline_pole;
#[path = "../import_step_thread.rs"]
mod f0_import_step_thread;
#[path = "../import_step_twisted_flank.rs"]
mod f0_import_step_twisted_flank;
#[path = "../index_swing.rs"]
mod f0_index_swing;
#[path = "../index_swing_horizontal.rs"]
mod f0_index_swing_horizontal;
#[path = "../index_swing_offset_line.rs"]
mod f0_index_swing_offset_line;
#[path = "../insert_outline_text.rs"]
mod f0_insert_outline_text;
#[path = "../insert_text.rs"]
mod f0_insert_text;
#[path = "../inverted_axis_display.rs"]
mod f0_inverted_axis_display;
#[path = "../keep_law.rs"]
mod f0_keep_law;
#[path = "../kept_parts_live.rs"]
mod f0_kept_parts_live;
#[path = "../ladder_entry_height.rs"]
mod f0_ladder_entry_height;
#[path = "../laid_cylinder_sim.rs"]
mod f0_laid_cylinder_sim;
#[path = "../lathe_blade_corner.rs"]
mod f0_lathe_blade_corner;
#[path = "../lathe_chuck.rs"]
mod f0_lathe_chuck;
#[path = "../lathe_cross_drill.rs"]
mod f0_lathe_cross_drill;
#[path = "../lathe_cycle_exit.rs"]
mod f0_lathe_cycle_exit;
#[path = "../lathe_field_sim.rs"]
mod f0_lathe_field_sim;
#[path = "../lathe_field_tools.rs"]
mod f0_lathe_field_tools;
#[path = "../lathe_nose_steel.rs"]
mod f0_lathe_nose_steel;
#[path = "../lathe_nose_steel_catalog.rs"]
mod f0_lathe_nose_steel_catalog;
#[path = "../lathe_nose_tip.rs"]
mod f0_lathe_nose_tip;
#[path = "../lathe_part_off_kerf.rs"]
mod f0_lathe_part_off_kerf;
#[path = "../lathe_post.rs"]
mod f0_lathe_post;
#[path = "../lathe_post_css.rs"]
mod f0_lathe_post_css;
#[path = "../lathe_post_g76.rs"]
mod f0_lathe_post_g76;
#[path = "../lathe_post_g76_schedule.rs"]
mod f0_lathe_post_g76_schedule;
#[path = "../lathe_post_g76_sources.rs"]
mod f0_lathe_post_g76_sources;
#[path = "../lathe_post_g76_start.rs"]
mod f0_lathe_post_g76_start;
#[path = "../lathe_post_inch.rs"]
mod f0_lathe_post_inch;
#[path = "../lathe_post_thread_dips.rs"]
mod f0_lathe_post_thread_dips;
#[path = "../lathe_post_tormach.rs"]
mod f0_lathe_post_tormach;
#[path = "../lathe_post_tormach_g30.rs"]
mod f0_lathe_post_tormach_g30;
#[path = "../lathe_post_tormach_g76_ladder.rs"]
mod f0_lathe_post_tormach_g76_ladder;
#[path = "../lathe_post_tormach_g76_start.rs"]
mod f0_lathe_post_tormach_g76_start;
#[path = "../lathe_post_tormach_thread.rs"]
mod f0_lathe_post_tormach_thread;
#[path = "../lathe_post_turn_radius.rs"]
mod f0_lathe_post_turn_radius;
#[path = "../lathe_spindle_fit.rs"]
mod f0_lathe_spindle_fit;
#[path = "../lathe_spindle_keyed.rs"]
mod f0_lathe_spindle_keyed;
#[path = "../lathe_spindle_law.rs"]
mod f0_lathe_spindle_law;
#[path = "../lathe_stroke.rs"]
mod f0_lathe_stroke;
#[path = "../lathe_thread_travel.rs"]
mod f0_lathe_thread_travel;
#[path = "../lathe_work_spindle.rs"]
mod f0_lathe_work_spindle;
#[path = "../lathe_workholding_kinds.rs"]
mod f0_lathe_workholding_kinds;
#[path = "../lathe_workholding_live.rs"]
mod f0_lathe_workholding_live;
#[path = "../lathe_workholding_mill_post.rs"]
mod f0_lathe_workholding_mill_post;
#[path = "../lathe_workholding_rpm.rs"]
mod f0_lathe_workholding_rpm;
#[path = "../lead_approach.rs"]
mod f0_lead_approach;
#[path = "../level_links.rs"]
mod f0_level_links;
#[path = "../linuxcnc_post.rs"]
mod f0_linuxcnc_post;
#[path = "../load_keeps_world.rs"]
mod f0_load_keeps_world;
#[path = "../logging.rs"]
mod f0_logging;
