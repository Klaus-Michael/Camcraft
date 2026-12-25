//! Test root: the test files a..b of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../accessory_collisions.rs"]
mod f0_accessory_collisions;
#[path = "../adaptive_fig8_crossing.rs"]
mod f0_adaptive_fig8_crossing;
#[path = "../adaptive_pass_start.rs"]
mod f0_adaptive_pass_start;
#[path = "../adaptive_pinch.rs"]
mod f0_adaptive_pinch;
#[path = "../adaptive_trochoid.rs"]
mod f0_adaptive_trochoid;
#[path = "../adaptive_zero_margin_island.rs"]
mod f0_adaptive_zero_margin_island;
#[path = "../after_op.rs"]
mod f0_after_op;
#[path = "../agie_native.rs"]
mod f0_agie_native;
#[path = "../ai_guide.rs"]
mod f0_ai_guide;
#[path = "../ai_http.rs"]
mod f0_ai_http;
#[path = "../ai_http_review.rs"]
mod f0_ai_http_review;
#[path = "../align_axes.rs"]
mod f0_align_axes;
#[path = "../align_axes_reapply.rs"]
mod f0_align_axes_reapply;
#[path = "../align_compose.rs"]
mod f0_align_compose;
#[path = "../altmill_machines.rs"]
mod f0_altmill_machines;
#[path = "../approach_rotary_order.rs"]
mod f0_approach_rotary_order;
#[path = "../arc_entry.rs"]
mod f0_arc_entry;
#[path = "../arc_turn_kinds.rs"]
mod f0_arc_turn_kinds;
#[path = "../arc_turn_params.rs"]
mod f0_arc_turn_params;
#[path = "../area_chains.rs"]
mod f0_area_chains;
#[path = "../area_controls.rs"]
mod f0_area_controls;
#[path = "../area_open.rs"]
mod f0_area_open;
#[path = "../area_outer_offset.rs"]
mod f0_area_outer_offset;
#[path = "../area_overhead.rs"]
mod f0_area_overhead;
#[path = "../area_picks.rs"]
mod f0_area_picks;
#[path = "../axis_align.rs"]
mod f0_axis_align;
#[path = "../axis_direction.rs"]
mod f0_axis_direction;
#[path = "../batch_undo.rs"]
mod f0_batch_undo;
#[path = "../between_setups.rs"]
mod f0_between_setups;
#[path = "../blind_floor.rs"]
mod f0_blind_floor;
#[path = "../blind_slot.rs"]
mod f0_blind_slot;
#[path = "../bore_core.rs"]
mod f0_bore_core;
#[path = "../bore_cycle.rs"]
mod f0_bore_cycle;
#[path = "../bore_entry.rs"]
mod f0_bore_entry;
#[path = "../bore_facet_sagitta.rs"]
mod f0_bore_facet_sagitta;
#[path = "../bore_helical.rs"]
mod f0_bore_helical;
#[path = "../bore_pass_start.rs"]
mod f0_bore_pass_start;
#[path = "../box_pick.rs"]
mod f0_box_pick;
#[path = "../break_through.rs"]
mod f0_break_through;
#[path = "../brother_hs_wire_post.rs"]
mod f0_brother_hs_wire_post;
#[path = "../brother_hs_wire_post_options.rs"]
mod f0_brother_hs_wire_post_options;
#[path = "../builtin_accessory.rs"]
mod f0_builtin_accessory;
#[path = "../builtin_vise.rs"]
mod f0_builtin_vise;
