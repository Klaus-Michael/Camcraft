//! Test root: the test files u..w of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../common/mod.rs"]
mod common;

#[path = "../units_in_refusals.rs"]
mod f0_units_in_refusals;
#[path = "../units_migrate.rs"]
mod f0_units_migrate;
#[path = "../unwritten_post.rs"]
mod f0_unwritten_post;
#[path = "../update_check.rs"]
mod f0_update_check;
#[path = "../update_model_stock_copies.rs"]
mod f0_update_model_stock_copies;
#[path = "../v_carve_op.rs"]
mod f0_v_carve_op;
#[path = "../vendor_tool_body.rs"]
mod f0_vendor_tool_body;
#[path = "../verify.rs"]
mod f0_verify;
#[path = "../verify_arc_reading.rs"]
mod f0_verify_arc_reading;
#[path = "../vertex_pick.rs"]
mod f0_vertex_pick;
#[path = "../vertical_rapid_stock.rs"]
mod f0_vertical_rapid_stock;
#[path = "../view_file.rs"]
mod f0_view_file;
#[path = "../view_prefs.rs"]
mod f0_view_prefs;
#[path = "../vise_needs_stock.rs"]
mod f0_vise_needs_stock;
#[path = "../vmc_stroke.rs"]
mod f0_vmc_stroke;
#[path = "../vouch_fidelity.rs"]
mod f0_vouch_fidelity;
#[path = "../vouch_fidelity_mcp.rs"]
mod f0_vouch_fidelity_mcp;
#[path = "../wall_arc_entry.rs"]
mod f0_wall_arc_entry;
#[path = "../wall_arc_ring.rs"]
mod f0_wall_arc_ring;
#[path = "../wall_column_gouge.rs"]
mod f0_wall_column_gouge;
#[path = "../warned_moves.rs"]
mod f0_warned_moves;
#[path = "../waterjet_machine.rs"]
mod f0_waterjet_machine;
#[path = "../waterjet_profile.rs"]
mod f0_waterjet_profile;
#[path = "../wcs_align.rs"]
mod f0_wcs_align;
#[path = "../wcs_flip.rs"]
mod f0_wcs_flip;
#[path = "../wcs_flip_post.rs"]
mod f0_wcs_flip_post;
#[path = "../wcs_flip_rotated.rs"]
mod f0_wcs_flip_rotated;
#[path = "../wcs_index.rs"]
mod f0_wcs_index;
#[path = "../wcs_roles.rs"]
mod f0_wcs_roles;
#[path = "../wcs_rotation_carry.rs"]
mod f0_wcs_rotation_carry;
#[path = "../wcs_rotation_control.rs"]
mod f0_wcs_rotation_control;
#[path = "../wcs_start.rs"]
mod f0_wcs_start;
#[path = "../wcs_tilt.rs"]
mod f0_wcs_tilt;
#[path = "../wcs_view_pose.rs"]
mod f0_wcs_view_pose;
#[path = "../wear_comp.rs"]
mod f0_wear_comp;
#[path = "../whole_model_pocket.rs"]
mod f0_whole_model_pocket;
#[path = "../winding_align.rs"]
mod f0_winding_align;
#[path = "../wire_4axis.rs"]
mod f0_wire_4axis;
#[path = "../wire_burnout.rs"]
mod f0_wire_burnout;
#[path = "../wire_contour.rs"]
mod f0_wire_contour;
#[path = "../wire_dxf_selection.rs"]
mod f0_wire_dxf_selection;
#[path = "../wire_fans.rs"]
mod f0_wire_fans;
#[path = "../wire_iso_decimal.rs"]
mod f0_wire_iso_decimal;
#[path = "../wire_post.rs"]
mod f0_wire_post;
#[path = "../wire_post_alias.rs"]
mod f0_wire_post_alias;
#[path = "../wire_readers.rs"]
mod f0_wire_readers;
#[path = "../wire_sharp_corners.rs"]
mod f0_wire_sharp_corners;
#[path = "../wire_stamp.rs"]
mod f0_wire_stamp;
#[path = "../wire_tabs.rs"]
mod f0_wire_tabs;
#[path = "../wire_taper.rs"]
mod f0_wire_taper;
#[path = "../wire_taper_angle.rs"]
mod f0_wire_taper_angle;
#[path = "../wire_taper_chord.rs"]
mod f0_wire_taper_chord;
#[path = "../wire_thread_outside.rs"]
mod f0_wire_thread_outside;
#[path = "../wire_tool.rs"]
mod f0_wire_tool;
#[path = "../wire_verify.rs"]
mod f0_wire_verify;
#[path = "../wire_verify_tol.rs"]
mod f0_wire_verify_tol;
