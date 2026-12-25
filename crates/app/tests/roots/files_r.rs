//! Test root: the test files r..r of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../read_only_open.rs"]
mod f0_read_only_open;
#[path = "../real_tip_contour.rs"]
mod f0_real_tip_contour;
#[path = "../ream_cycle.rs"]
mod f0_ream_cycle;
#[path = "../recent_files.rs"]
mod f0_recent_files;
#[path = "../recorded_post_streams.rs"]
mod f0_recorded_post_streams;
#[path = "../refusal_ghost.rs"]
mod f0_refusal_ghost;
#[path = "../refusal_location.rs"]
mod f0_refusal_location;
#[path = "../regression_models.rs"]
mod f0_regression_models;
#[path = "../remachining.rs"]
mod f0_remachining;
#[path = "../reopen_last.rs"]
mod f0_reopen_last;
#[path = "../repair_model.rs"]
mod f0_repair_model;
#[path = "../rest_across_setups.rs"]
mod f0_rest_across_setups;
#[path = "../rest_adaptive_op.rs"]
mod f0_rest_adaptive_op;
#[path = "../rest_floor_layer.rs"]
mod f0_rest_floor_layer;
#[path = "../rest_pocket.rs"]
mod f0_rest_pocket;
#[path = "../rest_previous_ops.rs"]
mod f0_rest_previous_ops;
#[path = "../ribbon.rs"]
mod f0_ribbon;
#[path = "../rigid_tapping.rs"]
mod f0_rigid_tapping;
#[path = "../rotary_contour_x.rs"]
mod f0_rotary_contour_x;
#[path = "../rotary_face_selection.rs"]
mod f0_rotary_face_selection;
#[path = "../rotary_feed_cap.rs"]
mod f0_rotary_feed_cap;
#[path = "../rotary_field_parity.rs"]
mod f0_rotary_field_parity;
#[path = "../rotary_fixtures.rs"]
mod f0_rotary_fixtures;
#[path = "../rotary_height_rows_8034.rs"]
mod f0_rotary_height_rows_8034;
#[path = "../rotary_flow_band.rs"]
mod f0_rotary_flow_band;
#[path = "../rotary_flow_closed_loops.rs"]
mod f0_rotary_flow_closed_loops;
#[path = "../rotary_flow_flat_tool.rs"]
mod f0_rotary_flow_flat_tool;
#[path = "../rotary_flow_lap.rs"]
mod f0_rotary_flow_lap;
#[path = "../rotary_flow_prior_cuts.rs"]
mod f0_rotary_flow_prior_cuts;
#[path = "../rotary_flow_prior_reads.rs"]
mod f0_rotary_flow_prior_reads;
#[path = "../rotary_flow_sides.rs"]
mod f0_rotary_flow_sides;
#[path = "../rotary_flow_stepdown.rs"]
mod f0_rotary_flow_stepdown;
#[path = "../rotary_guided_flat_tool.rs"]
mod f0_rotary_guided_flat_tool;
#[path = "../rotary_guided_stepdown.rs"]
mod f0_rotary_guided_stepdown;
#[path = "../rotary_leave.rs"]
mod f0_rotary_leave;
#[path = "../rotary_leave_review.rs"]
mod f0_rotary_leave_review;
#[path = "../rotary_letter.rs"]
mod f0_rotary_letter;
#[path = "../rotary_parallel_flat_tool.rs"]
mod f0_rotary_parallel_flat_tool;
#[path = "../rotary_parallel_keyway.rs"]
mod f0_rotary_parallel_keyway;
#[path = "../rotary_pass_lead.rs"]
mod f0_rotary_pass_lead;
#[path = "../rotary_pass_lead_combos.rs"]
mod f0_rotary_pass_lead_combos;
#[path = "../rotary_parallel_stepdown.rs"]
mod f0_rotary_parallel_stepdown;
#[path = "../rotary_rings_about_y.rs"]
mod f0_rotary_rings_about_y;
#[path = "../rotary_stated_axis.rs"]
mod f0_rotary_stated_axis;
#[path = "../rotary_subplate.rs"]
mod f0_rotary_subplate;
#[path = "../rotary_subplate_standing.rs"]
mod f0_rotary_subplate_standing;
#[path = "../rotary_verify.rs"]
mod f0_rotary_verify;
#[path = "../rotated_wcs.rs"]
mod f0_rotated_wcs;
#[path = "../roughing2d.rs"]
mod f0_roughing2d;
#[path = "../router_kind.rs"]
mod f0_router_kind;
