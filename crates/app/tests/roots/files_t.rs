//! Test root: the test files t..t of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../tap_hand.rs"]
mod f0_tap_hand;
#[path = "../tap_sim.rs"]
mod f0_tap_sim;
#[path = "../tapping_mode.rs"]
mod f0_tapping_mode;
#[path = "../thread_boss.rs"]
mod f0_thread_boss;
#[path = "../thread_entry.rs"]
mod f0_thread_entry;
#[path = "../thread_insert.rs"]
mod f0_thread_insert;
#[path = "../thread_mill.rs"]
mod f0_thread_mill;
#[path = "../thread_mill_rim.rs"]
mod f0_thread_mill_rim;
#[path = "../thread_passes.rs"]
mod f0_thread_passes;
#[path = "../through_drill_counterbore.rs"]
mod f0_through_drill_counterbore;
#[path = "../tilt.rs"]
mod f0_tilt;
#[path = "../tilt_a180.rs"]
mod f0_tilt_a180;
#[path = "../tilt_a180_routes.rs"]
mod f0_tilt_a180_routes;
#[path = "../tilt_band_dip.rs"]
mod f0_tilt_band_dip;
#[path = "../tilt_basis0_edited_file.rs"]
mod f0_tilt_basis0_edited_file;
#[path = "../tilt_heights.rs"]
mod f0_tilt_heights;
#[path = "../tilt_stock_cap.rs"]
mod f0_tilt_stock_cap;
#[path = "../tilted_gouge.rs"]
mod f0_tilted_gouge;
#[path = "../tilted_gouge_kinds.rs"]
mod f0_tilted_gouge_kinds;
#[path = "../tinyg_post.rs"]
mod f0_tinyg_post;
#[path = "../tool_after_state.rs"]
mod f0_tool_after_state;
#[path = "../tool_body.rs"]
mod f0_tool_body;
#[path = "../tool_body_assembly.rs"]
mod f0_tool_body_assembly;
#[path = "../tool_body_bands.rs"]
mod f0_tool_body_bands;
#[path = "../tool_body_beside_shank.rs"]
mod f0_tool_body_beside_shank;
#[path = "../tool_body_drill_probe.rs"]
mod f0_tool_body_drill_probe;
#[path = "../tool_body_judged.rs"]
mod f0_tool_body_judged;
#[path = "../tool_body_view.rs"]
mod f0_tool_body_view;
#[path = "../tool_catalog_fields.rs"]
mod f0_tool_catalog_fields;
#[path = "../tool_csys.rs"]
mod f0_tool_csys;
#[path = "../tool_cutter_params.rs"]
mod f0_tool_cutter_params;
#[path = "../tool_cutter_profile.rs"]
mod f0_tool_cutter_profile;
#[path = "../tool_cutting_rows.rs"]
mod f0_tool_cutting_rows;
#[path = "../tool_dxf_profile.rs"]
mod f0_tool_dxf_profile;
#[path = "../tool_dxf_profile_mcp.rs"]
mod f0_tool_dxf_profile_mcp;
#[path = "../tool_gate.rs"]
mod f0_tool_gate;
#[path = "../tool_import_modes.rs"]
mod f0_tool_import_modes;
#[path = "../tool_law.rs"]
mod f0_tool_law;
#[path = "../tool_library.rs"]
mod f0_tool_library;
#[path = "../tool_library_holders.rs"]
mod f0_tool_library_holders;
#[path = "../tool_list.rs"]
mod f0_tool_list;
#[path = "../tool_list_export_holder.rs"]
mod f0_tool_list_export_holder;
#[path = "../tool_neck_laws.rs"]
mod f0_tool_neck_laws;
#[path = "../tool_numbers.rs"]
mod f0_tool_numbers;
#[path = "../tool_reservations.rs"]
mod f0_tool_reservations;
#[path = "../tool_reservations_extra.rs"]
mod f0_tool_reservations_extra;
#[path = "../tool_reservations_version.rs"]
mod f0_tool_reservations_version;
#[path = "../tool_spun_profile.rs"]
mod f0_tool_spun_profile;
#[path = "../tool_table.rs"]
mod f0_tool_table;
#[path = "../top_plane_noise.rs"]
mod f0_top_plane_noise;
#[path = "../top_stock.rs"]
mod f0_top_stock;
#[path = "../top_z_stock_over.rs"]
mod f0_top_z_stock_over;
#[path = "../tormach_end_units.rs"]
mod f0_tormach_end_units;
#[path = "../tormach_fourth_axis.rs"]
mod f0_tormach_fourth_axis;
#[path = "../tormach_lathes.rs"]
mod f0_tormach_lathes;
#[path = "../tormach_machines.rs"]
mod f0_tormach_machines;
#[path = "../tormach_post.rs"]
mod f0_tormach_post;
#[path = "../tormach_program_end.rs"]
mod f0_tormach_program_end;
#[path = "../tormach_routers.rs"]
mod f0_tormach_routers;
#[path = "../tormach_safe_retract.rs"]
mod f0_tormach_safe_retract;
#[path = "../tormach_toolchange_lift.rs"]
mod f0_tormach_toolchange_lift;
#[path = "../tormach_wrapped_a.rs"]
mod f0_tormach_wrapped_a;
#[path = "../trochoid_confine.rs"]
mod f0_trochoid_confine;
#[path = "../trochoid_law.rs"]
mod f0_trochoid_law;
#[path = "../trochoid_op.rs"]
mod f0_trochoid_op;
#[path = "../trunnion_schema.rs"]
mod f0_trunnion_schema;
#[path = "../turn_pivot.rs"]
mod f0_turn_pivot;
