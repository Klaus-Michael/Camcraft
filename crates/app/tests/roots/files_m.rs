//! Test root: the test files m..m of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../mach4_builtin.rs"]
mod f0_mach4_builtin;
#[path = "../machine.rs"]
mod f0_machine;
#[path = "../machine_arc_sweep.rs"]
mod f0_machine_arc_sweep;
#[path = "../machine_assign.rs"]
mod f0_machine_assign;
#[path = "../machine_controller.rs"]
mod f0_machine_controller;
#[path = "../machine_default_holder.rs"]
mod f0_machine_default_holder;
#[path = "../machine_edit.rs"]
mod f0_machine_edit;
#[path = "../machine_field_refusals.rs"]
mod f0_machine_field_refusals;
#[path = "../machine_key_order.rs"]
mod f0_machine_key_order;
#[path = "../machine_library.rs"]
mod f0_machine_library;
#[path = "../machine_switch.rs"]
mod f0_machine_switch;
#[path = "../makera_z1.rs"]
mod f0_makera_z1;
#[path = "../mark_floor.rs"]
mod f0_mark_floor;
#[path = "../mcp_accessory.rs"]
mod f0_mcp_accessory;
#[path = "../mcp_align_axes.rs"]
mod f0_mcp_align_axes;
#[path = "../mcp_chamfer_minimum_radius.rs"]
mod f0_mcp_chamfer_minimum_radius;
#[path = "../mcp_compact.rs"]
mod f0_mcp_compact;
#[path = "../mcp_coolant.rs"]
mod f0_mcp_coolant;
#[path = "../mcp_cutting.rs"]
mod f0_mcp_cutting;
#[path = "../mcp_deburr.rs"]
mod f0_mcp_deburr;
#[path = "../mcp_deburr_incomplete.rs"]
mod f0_mcp_deburr_incomplete;
#[path = "../mcp_delete_tool.rs"]
mod f0_mcp_delete_tool;
#[path = "../mcp_doc_drift.rs"]
mod f0_mcp_doc_drift;
#[path = "../mcp_dxf.rs"]
mod f0_mcp_dxf;
#[path = "../mcp_edit_machine.rs"]
mod f0_mcp_edit_machine;
#[path = "../mcp_edit_tool.rs"]
mod f0_mcp_edit_tool;
#[path = "../mcp_enum_patch.rs"]
mod f0_mcp_enum_patch;
#[path = "../mcp_failed_state.rs"]
mod f0_mcp_failed_state;
#[path = "../mcp_fixture_profile.rs"]
mod f0_mcp_fixture_profile;
#[path = "../mcp_fixture_turn.rs"]
mod f0_mcp_fixture_turn;
#[path = "../mcp_generate.rs"]
mod f0_mcp_generate;
#[path = "../mcp_holder.rs"]
mod f0_mcp_holder;
#[path = "../mcp_lay_face.rs"]
mod f0_mcp_lay_face;
#[path = "../mcp_list_features_outside.rs"]
mod f0_mcp_list_features_outside;
#[path = "../mcp_machine_post.rs"]
mod f0_mcp_machine_post;
#[path = "../mcp_mod_vise.rs"]
mod f0_mcp_mod_vise;
#[path = "../mcp_model.rs"]
mod f0_mcp_model;
#[path = "../mcp_model_delete.rs"]
mod f0_mcp_model_delete;
#[path = "../mcp_model_delete_refs.rs"]
mod f0_mcp_model_delete_refs;
#[path = "../mcp_multiaxis_deburr.rs"]
mod f0_mcp_multiaxis_deburr;
#[path = "../mcp_multiaxis_deburr_post.rs"]
mod f0_mcp_multiaxis_deburr_post;
#[path = "../mcp_order.rs"]
mod f0_mcp_order;
#[path = "../mcp_part_kerf.rs"]
mod f0_mcp_part_kerf;
#[path = "../mcp_pick.rs"]
mod f0_mcp_pick;
#[path = "../mcp_plasma.rs"]
mod f0_mcp_plasma;
#[path = "../mcp_plate.rs"]
mod f0_mcp_plate;
#[path = "../mcp_pockets.rs"]
mod f0_mcp_pockets;
#[path = "../mcp_post_options.rs"]
mod f0_mcp_post_options;
#[path = "../mcp_render.rs"]
mod f0_mcp_render;
#[path = "../mcp_rotary_flow.rs"]
mod f0_mcp_rotary_flow;
#[path = "../mcp_rotary_stack.rs"]
mod f0_mcp_rotary_stack;
#[path = "../mcp_self_centering_vise.rs"]
mod f0_mcp_self_centering_vise;
#[path = "../mcp_setup.rs"]
mod f0_mcp_setup;
#[path = "../mcp_setup_mount_trace.rs"]
mod f0_mcp_setup_mount_trace;
#[path = "../mcp_setup_moves.rs"]
mod f0_mcp_setup_moves;
#[path = "../mcp_sheet_job.rs"]
mod f0_mcp_sheet_job;
#[path = "../mcp_slot_undercut.rs"]
mod f0_mcp_slot_undercut;
#[path = "../mcp_thread_infeed.rs"]
mod f0_mcp_thread_infeed;
#[path = "../mcp_tool_body.rs"]
mod f0_mcp_tool_body;
#[path = "../mcp_tool_number.rs"]
mod f0_mcp_tool_number;
#[path = "../mcp_undercut_fixture.rs"]
mod f0_mcp_undercut_fixture;
#[path = "../mcp_planner.rs"]
mod f0_mcp_planner;
#[path = "../mcp_units.rs"]
mod f0_mcp_units;
#[path = "../mcp_verify.rs"]
mod f0_mcp_verify;
#[path = "../mcp_vise.rs"]
mod f0_mcp_vise;
#[path = "../mcp_waterjet.rs"]
mod f0_mcp_waterjet;
#[path = "../mcp_wcs_features.rs"]
mod f0_mcp_wcs_features;
#[path = "../mcp_wire_contour.rs"]
mod f0_mcp_wire_contour;
#[path = "../mcp_work_offset.rs"]
mod f0_mcp_work_offset;
#[path = "../mcp_workholding.rs"]
mod f0_mcp_workholding;
#[path = "../microarc_test_part.rs"]
mod f0_microarc_test_part;
#[path = "../mill2d_b.rs"]
mod f0_mill2d_b;
#[path = "../mill2d_c.rs"]
mod f0_mill2d_c;
#[path = "../mod_vise.rs"]
mod f0_mod_vise;
#[path = "../mod_vise_edit.rs"]
mod f0_mod_vise_edit;
#[path = "../mod_vise_plate.rs"]
mod f0_mod_vise_plate;
#[path = "../model_fidelity.rs"]
mod f0_model_fidelity;
#[path = "../model_fidelity_cause.rs"]
mod f0_model_fidelity_cause;
#[path = "../model_fidelity_causes.rs"]
mod f0_model_fidelity_causes;
#[path = "../model_fidelity_wide.rs"]
mod f0_model_fidelity_wide;
#[path = "../model_link.rs"]
mod f0_model_link;
#[path = "../model_solid_ranges.rs"]
mod f0_model_solid_ranges;
#[path = "../move_interpenetration.rs"]
mod f0_move_interpenetration;
#[path = "../move_model_stock.rs"]
mod f0_move_model_stock;
