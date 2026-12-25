//! Test root: the test files s..s of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../common/mod.rs"]
mod common;

#[path = "../save_overwrite_guard.rs"]
mod f0_save_overwrite_guard;
#[path = "../scripting.rs"]
mod f0_scripting;
#[path = "../section_mode.rs"]
mod f0_section_mode;
#[path = "../self_centering_grip_jaw.rs"]
mod f0_self_centering_grip_jaw;
#[path = "../self_centering_vise.rs"]
mod f0_self_centering_vise;
#[path = "../self_centering_vise_tilted.rs"]
mod f0_self_centering_vise_tilted;
#[path = "../setup_align.rs"]
mod f0_setup_align;
#[path = "../setup_align_2d_area.rs"]
mod f0_setup_align_2d_area;
#[path = "../setup_align_2d_kinds.rs"]
mod f0_setup_align_2d_kinds;
#[path = "../setup_align_3d.rs"]
mod f0_setup_align_3d;
#[path = "../setup_align_chamfer.rs"]
mod f0_setup_align_chamfer;
#[path = "../setup_align_deburr.rs"]
mod f0_setup_align_deburr;
#[path = "../setup_align_hole_kinds.rs"]
mod f0_setup_align_hole_kinds;
#[path = "../setup_align_lathe.rs"]
mod f0_setup_align_lathe;
#[path = "../setup_align_mill_turn.rs"]
mod f0_setup_align_mill_turn;
#[path = "../setup_align_multiaxis.rs"]
mod f0_setup_align_multiaxis;
#[path = "../setup_align_non_mill.rs"]
mod f0_setup_align_non_mill;
#[path = "../setup_align_probe_kinds.rs"]
mod f0_setup_align_probe_kinds;
#[path = "../setup_carry.rs"]
mod f0_setup_carry;
#[path = "../setup_carry_credits.rs"]
mod f0_setup_carry_credits;
#[path = "../setup_carry_side.rs"]
mod f0_setup_carry_side;
#[path = "../setup_creation_order.rs"]
mod f0_setup_creation_order;
#[path = "../setup_defines_wcs.rs"]
mod f0_setup_defines_wcs;
#[path = "../setup_delete_order.rs"]
mod f0_setup_delete_order;
#[path = "../setup_mount.rs"]
mod f0_setup_mount;
#[path = "../setup_mount_trace.rs"]
mod f0_setup_mount_trace;
#[path = "../setup_mounts_post.rs"]
mod f0_setup_mounts_post;
#[path = "../setup_move_order.rs"]
mod f0_setup_move_order;
#[path = "../setup_post_options.rs"]
mod f0_setup_post_options;
#[path = "../setup_relative.rs"]
mod f0_setup_relative;
#[path = "../setup_reorder.rs"]
mod f0_setup_reorder;
#[path = "../setup_sheet.rs"]
mod f0_setup_sheet;
#[path = "../setup_stock_carried.rs"]
mod f0_setup_stock_carried;
#[path = "../setup_stock_copy.rs"]
mod f0_setup_stock_copy;
#[path = "../setup_stock_source.rs"]
mod f0_setup_stock_source;
#[path = "../setup_stock_view.rs"]
mod f0_setup_stock_view;
#[path = "../setup_wcs.rs"]
mod f0_setup_wcs;
#[path = "../setups.rs"]
mod f0_setups;
#[path = "../shared_face_bodies.rs"]
mod f0_shared_face_bodies;
#[path = "../shared_face_bodies_finish.rs"]
mod f0_shared_face_bodies_finish;
#[path = "../shipped_from_disk.rs"]
mod f0_shipped_from_disk;
#[path = "../short_arc_lattice.rs"]
mod f0_short_arc_lattice;
#[path = "../sim.rs"]
mod f0_sim;
#[path = "../sim_job.rs"]
mod f0_sim_job;
#[path = "../sim_lathe_body.rs"]
mod f0_sim_lathe_body;
#[path = "../sim_op_step_stock.rs"]
mod f0_sim_op_step_stock;
#[path = "../sim_tool_body.rs"]
mod f0_sim_tool_body;
#[path = "../sim_tool_drawn_holder.rs"]
mod f0_sim_tool_drawn_holder;
#[path = "../sinker_burn.rs"]
mod f0_sinker_burn;
#[path = "../sinker_burn_held.rs"]
mod f0_sinker_burn_held;
#[path = "../sinker_cavity_outline.rs"]
mod f0_sinker_cavity_outline;
#[path = "../sinker_electrode.rs"]
mod f0_sinker_electrode;
#[path = "../sinker_electrode_body.rs"]
mod f0_sinker_electrode_body;
#[path = "../sinker_electrode_mcp.rs"]
mod f0_sinker_electrode_mcp;
#[path = "../sinker_fixture_gate.rs"]
mod f0_sinker_fixture_gate;
#[path = "../sinker_orbit.rs"]
mod f0_sinker_orbit;
#[path = "../sinker_side.rs"]
mod f0_sinker_side;
#[path = "../sinker_undersize.rs"]
mod f0_sinker_undersize;
#[path = "../sinker_wear.rs"]
mod f0_sinker_wear;
#[path = "../sinumerik_810m_post.rs"]
mod f0_sinumerik_810m_post;
#[path = "../sinumerik_safe_retract.rs"]
mod f0_sinumerik_safe_retract;
#[path = "../sinumerik_work_offsets.rs"]
mod f0_sinumerik_work_offsets;
#[path = "../sketch_engrave_trace.rs"]
mod f0_sketch_engrave_trace;
#[path = "../sketch_profile.rs"]
mod f0_sketch_profile;
#[path = "../sketch_project.rs"]
mod f0_sketch_project;
#[path = "../slot_caps.rs"]
mod f0_slot_caps;
#[path = "../slot_dxf_sketch.rs"]
mod f0_slot_dxf_sketch;
#[path = "../slot_extension.rs"]
mod f0_slot_extension;
#[path = "../slot_pick_refusals.rs"]
mod f0_slot_pick_refusals;
#[path = "../slot_picks.rs"]
mod f0_slot_picks;
#[path = "../slot_start_exit.rs"]
mod f0_slot_start_exit;
#[path = "../slot_tool_fit.rs"]
mod f0_slot_tool_fit;
#[path = "../smoothing.rs"]
mod f0_smoothing;
#[path = "../sodick_alc400g.rs"]
mod f0_sodick_alc400g;
#[path = "../sodick_wire_dielectric.rs"]
mod f0_sodick_wire_dielectric;
#[path = "../sodick_wire_passes.rs"]
mod f0_sodick_wire_passes;
#[path = "../sodick_wire_post.rs"]
mod f0_sodick_wire_post;
#[path = "../solid_law.rs"]
mod f0_solid_law;
#[path = "../spot_drill_mouth.rs"]
mod f0_spot_drill_mouth;
#[path = "../spot_drill_verify.rs"]
mod f0_spot_drill_verify;
#[path = "../stale_rapid_law.rs"]
mod f0_stale_rapid_law;
#[path = "../start_exit_shared.rs"]
mod f0_start_exit_shared;
#[path = "../step_budget.rs"]
mod f0_step_budget;
#[path = "../step_chord_units.rs"]
mod f0_step_chord_units;
#[path = "../step_fidelity.rs"]
mod f0_step_fidelity;
#[path = "../step_units_import.rs"]
mod f0_step_units_import;
#[path = "../stepped_stock_link.rs"]
mod f0_stepped_stock_link;
#[path = "../stepped_stock_rapid.rs"]
mod f0_stepped_stock_rapid;
#[path = "../stitch_cross.rs"]
mod f0_stitch_cross;
#[path = "../stage_edit.rs"]
mod f0_stage_edit;
#[path = "../stage_trace.rs"]
mod f0_stage_trace;
#[path = "../stock_axis.rs"]
mod f0_stock_axis;
#[path = "../stock_copy_hole.rs"]
mod f0_stock_copy_hole;
#[path = "../stock_corner_left.rs"]
mod f0_stock_corner_left;
#[path = "../stock_corner_left_cmd.rs"]
mod f0_stock_corner_left_cmd;
#[path = "../stock_engine_agreement.rs"]
mod f0_stock_engine_agreement;
#[path = "../stock_export.rs"]
mod f0_stock_export;
#[path = "../stock_fit_fixtures.rs"]
mod f0_stock_fit_fixtures;
#[path = "../stock_in_vise_sim.rs"]
mod f0_stock_in_vise_sim;
#[path = "../stock_play_cost_bench.rs"]
mod f0_stock_play_cost_bench;
#[path = "../stock_play_picture.rs"]
mod f0_stock_play_picture;
#[path = "../stock_play_stop.rs"]
mod f0_stock_play_stop;
#[path = "../stock_material_in_force.rs"]
mod f0_stock_material_in_force;
#[path = "../stock_shape_stream.rs"]
mod f0_stock_shape_stream;
#[path = "../stock_sim_document.rs"]
mod f0_stock_sim_document;
#[path = "../stock_source_cross_drill.rs"]
mod f0_stock_source_cross_drill;
#[path = "../stock_source_law.rs"]
mod f0_stock_source_law;
#[path = "../stock_source_law_mcp.rs"]
mod f0_stock_source_law_mcp;
#[path = "../stock_source_verdict.rs"]
mod f0_stock_source_verdict;
#[path = "../stock_stamp.rs"]
mod f0_stock_stamp;
#[path = "../stock_view.rs"]
mod f0_stock_view;
#[path = "../strategy_fallback.rs"]
mod f0_strategy_fallback;
#[path = "../suppressed_rest.rs"]
mod f0_suppressed_rest;
