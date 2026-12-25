//! Test root: the test files n..p of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../common/mod.rs"]
mod common;

#[path = "../narrow_band.rs"]
mod f0_narrow_band;
#[path = "../neighbour_law.rs"]
mod f0_neighbour_law;
#[path = "../obj_vertex_records.rs"]
mod f0_obj_vertex_records;
#[path = "../one_wcs.rs"]
mod f0_one_wcs;
#[path = "../open_band.rs"]
mod f0_open_band;
#[path = "../opening_rotary_pose.rs"]
mod f0_opening_rotary_pose;
#[path = "../operation_metadata.rs"]
mod f0_operation_metadata;
#[path = "../opframe_picks.rs"]
mod f0_opframe_picks;
#[path = "../opframe_seam.rs"]
mod f0_opframe_seam;
#[path = "../orient_dropdowns.rs"]
mod f0_orient_dropdowns;
#[path = "../part_off_saved_before_3452.rs"]
mod f0_part_off_saved_before_3452;
#[path = "../per_op_files.rs"]
mod f0_per_op_files;
#[path = "../per_op_script_options.rs"]
mod f0_per_op_script_options;
#[path = "../pick.rs"]
mod f0_pick;
#[path = "../pick_agnostic.rs"]
mod f0_pick_agnostic;
#[path = "../pick_doors.rs"]
mod f0_pick_doors;
#[path = "../plane_align.rs"]
mod f0_plane_align;
#[path = "../plane_align_edges.rs"]
mod f0_plane_align_edges;
#[path = "../plasma_cut_data.rs"]
mod f0_plasma_cut_data;
#[path = "../plasma_gate.rs"]
mod f0_plasma_gate;
#[path = "../plasma_machine.rs"]
mod f0_plasma_machine;
#[path = "../plasma_post.rs"]
mod f0_plasma_post;
#[path = "../plasma_post_refusals.rs"]
mod f0_plasma_post_refusals;
#[path = "../plasma_profile.rs"]
mod f0_plasma_profile;
#[path = "../plunge_depth_tab.rs"]
mod f0_plunge_depth_tab;
#[path = "../plunge_rest_rough.rs"]
mod f0_plunge_rest_rough;
#[path = "../pocket3d_air_band.rs"]
mod f0_pocket3d_air_band;
#[path = "../pocket3d_air_thin_stock.rs"]
mod f0_pocket3d_air_thin_stock;
#[path = "../pocket3d_helix_island.rs"]
mod f0_pocket3d_helix_island;
#[path = "../pocket3d_open_side.rs"]
mod f0_pocket3d_open_side;
#[path = "../pocket3d_pass_start.rs"]
mod f0_pocket3d_pass_start;
#[path = "../pocket3d_reach.rs"]
mod f0_pocket3d_reach;
#[path = "../pocket3d_stock_hull.rs"]
mod f0_pocket3d_stock_hull;
#[path = "../pocket3d_trochoid.rs"]
mod f0_pocket3d_trochoid;
#[path = "../pocket_no_adaptive.rs"]
mod f0_pocket_no_adaptive;
#[path = "../pocket_overhead.rs"]
mod f0_pocket_overhead;
#[path = "../pocket_power_bite.rs"]
mod f0_pocket_power_bite;
#[path = "../pocket_recognition.rs"]
mod f0_pocket_recognition;
#[path = "../points_align.rs"]
mod f0_points_align;
#[path = "../posed_contact.rs"]
mod f0_posed_contact;
#[path = "../post_cycle_feed_spindle.rs"]
mod f0_post_cycle_feed_spindle;
#[path = "../post_not_judged.rs"]
mod f0_post_not_judged;
#[path = "../post_script_options.rs"]
mod f0_post_script_options;
#[path = "../post_serves_kind.rs"]
mod f0_post_serves_kind;
#[path = "../post_serves_plasma.rs"]
mod f0_post_serves_plasma;
#[path = "../post_source.rs"]
mod f0_post_source;
#[path = "../post_spindle_rule_all.rs"]
mod f0_post_spindle_rule_all;
#[path = "../post_unit_word.rs"]
mod f0_post_unit_word;
#[path = "../posting.rs"]
mod f0_posting;
#[path = "../posting_rotaries_first.rs"]
mod f0_posting_rotaries_first;
#[path = "../predrilled_entry.rs"]
mod f0_predrilled_entry;
#[path = "../probe_import.rs"]
mod f0_probe_import;
#[path = "../probe_no_coolant.rs"]
mod f0_probe_no_coolant;
#[path = "../probe_only_sim.rs"]
mod f0_probe_only_sim;
#[path = "../probe_op.rs"]
mod f0_probe_op;
#[path = "../probe_pick.rs"]
mod f0_probe_pick;
#[path = "../probe_reach.rs"]
mod f0_probe_reach;
#[path = "../probe_search.rs"]
mod f0_probe_search;
#[path = "../probe_spindle_range.rs"]
mod f0_probe_spindle_range;
#[path = "../program_comments.rs"]
mod f0_program_comments;
#[path = "../program_entry.rs"]
mod f0_program_entry;
#[path = "../program_info.rs"]
mod f0_program_info;
#[path = "../program_units.rs"]
mod f0_program_units;
#[path = "../project_roundtrip.rs"]
mod f0_project_roundtrip;
#[path = "../project_tool_refusal.rs"]
mod f0_project_tool_refusal;
