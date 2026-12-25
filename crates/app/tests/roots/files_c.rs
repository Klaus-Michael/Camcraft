//! Test root: the test files c..c of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../c_axis_fixture.rs"]
mod f0_c_axis_fixture;
#[path = "../c_axis_live.rs"]
mod f0_c_axis_live;
#[path = "../c_axis_live_world.rs"]
mod f0_c_axis_live_world;
#[path = "../c_axis_unwind.rs"]
mod f0_c_axis_unwind;
#[path = "../cadmpeg_import.rs"]
mod f0_cadmpeg_import;
#[path = "../carried_corner_rest.rs"]
mod f0_carried_corner_rest;
#[path = "../carried_engine_agreement.rs"]
mod f0_carried_engine_agreement;
#[path = "../carried_fixture_guards.rs"]
mod f0_carried_fixture_guards;
#[path = "../carried_fixture_shape.rs"]
mod f0_carried_fixture_shape;
#[path = "../carried_fixture_one_piece.rs"]
mod f0_carried_fixture_one_piece;
#[path = "../carried_fixture_open_clearance.rs"]
mod f0_carried_fixture_open_clearance;
#[path = "../carried_fixture_open_rib.rs"]
mod f0_carried_fixture_open_rib;
#[path = "../carried_fixture_side_contact.rs"]
mod f0_carried_fixture_side_contact;
#[path = "../carried_fixture_side_exact.rs"]
mod f0_carried_fixture_side_exact;
#[path = "../carried_fixtures_cache.rs"]
mod f0_carried_fixtures_cache;
#[path = "../carried_stock_entry.rs"]
mod f0_carried_stock_entry;
#[path = "../carried_turned_cache.rs"]
mod f0_carried_turned_cache;
#[path = "../carried_verify.rs"]
mod f0_carried_verify;
#[path = "../carried_vise_seat.rs"]
mod f0_carried_vise_seat;
#[path = "../carvera_machines.rs"]
mod f0_carvera_machines;
#[path = "../carvera_post.rs"]
mod f0_carvera_post;
#[path = "../center_cut_owed.rs"]
mod f0_center_cut_owed;
#[path = "../centre_pick.rs"]
mod f0_centre_pick;
#[path = "../chamfer_minimum_radius.rs"]
mod f0_chamfer_minimum_radius;
#[path = "../chamfer_modelled_edge.rs"]
mod f0_chamfer_modelled_edge;
#[path = "../chamfer_open_edges.rs"]
mod f0_chamfer_open_edges;
#[path = "../chamfer_partly_bevelled.rs"]
mod f0_chamfer_partly_bevelled;
#[path = "../circle_centre.rs"]
mod f0_circle_centre;
#[path = "../circular_arcs.rs"]
mod f0_circular_arcs;
#[path = "../circular_entity_law.rs"]
mod f0_circular_entity_law;
#[path = "../circular_pick.rs"]
mod f0_circular_pick;
#[path = "../circular_pick_law.rs"]
mod f0_circular_pick_law;
#[path = "../circular_ring_links.rs"]
mod f0_circular_ring_links;
#[path = "../circular_stay_down.rs"]
mod f0_circular_stay_down;
#[path = "../clearance_in_stock.rs"]
mod f0_clearance_in_stock;
#[path = "../cli.rs"]
mod f0_cli;
#[path = "../cli_post_findings.rs"]
mod f0_cli_post_findings;
#[path = "../climb_direction.rs"]
mod f0_climb_direction;
#[path = "../coarse_contain.rs"]
mod f0_coarse_contain;
#[path = "../coarse_cross_drill.rs"]
mod f0_coarse_cross_drill;
#[path = "../coarse_laws.rs"]
mod f0_coarse_laws;
#[path = "../coarse_probe_plasma.rs"]
mod f0_coarse_probe_plasma;
#[path = "../coarse_rims.rs"]
mod f0_coarse_rims;
#[path = "../commands_undo.rs"]
mod f0_commands_undo;
#[path = "../conformance.rs"]
mod f0_conformance;
#[path = "../contour_arc_fit_wall.rs"]
mod f0_contour_arc_fit_wall;
#[path = "../contour_arc_sim.rs"]
mod f0_contour_arc_sim;
#[path = "../contour_auto_level.rs"]
mod f0_contour_auto_level;
#[path = "../contour_dxf_profiles.rs"]
mod f0_contour_dxf_profiles;
#[path = "../contour_dxf_sketch.rs"]
mod f0_contour_dxf_sketch;
#[path = "../contour_dxf_sketch_mixed.rs"]
mod f0_contour_dxf_sketch_mixed;
#[path = "../contour_dxf_sketch_verify.rs"]
mod f0_contour_dxf_sketch_verify;
#[path = "../contour_none_lead.rs"]
mod f0_contour_none_lead;
#[path = "../contour_open_side.rs"]
mod f0_contour_open_side;
#[path = "../contour_outside_hole.rs"]
mod f0_contour_outside_hole;
#[path = "../contour_plate_whole_model.rs"]
mod f0_contour_plate_whole_model;
#[path = "../contour_start_point.rs"]
mod f0_contour_start_point;
#[path = "../contour_stock_run.rs"]
mod f0_contour_stock_run;
#[path = "../contour_tab_positions.rs"]
mod f0_contour_tab_positions;
#[path = "../contour_whole_step.rs"]
mod f0_contour_whole_step;
#[path = "../control_comp.rs"]
mod f0_control_comp;
#[path = "../control_comp_entry.rs"]
mod f0_control_comp_entry;
#[path = "../coolant.rs"]
mod f0_coolant;
#[path = "../coolant_air.rs"]
mod f0_coolant_air;
#[path = "../coolant_followups.rs"]
mod f0_coolant_followups;
#[path = "../copy_review.rs"]
mod f0_copy_review;
#[path = "../corner_blend.rs"]
mod f0_corner_blend;
#[path = "../corner_relief.rs"]
mod f0_corner_relief;
#[path = "../corner_relief_safety.rs"]
mod f0_corner_relief_safety;
#[path = "../corner_relief_serialization.rs"]
mod f0_corner_relief_serialization;
#[path = "../countersink_cone_verify.rs"]
mod f0_countersink_cone_verify;
#[path = "../cross_drill_neighbours.rs"]
mod f0_cross_drill_neighbours;
#[path = "../cut_recipe.rs"]
mod f0_cut_recipe;
#[path = "../cutter_hand.rs"]
mod f0_cutter_hand;
#[path = "../cutting_data.rs"]
mod f0_cutting_data;
#[path = "../cutting_router.rs"]
mod f0_cutting_router;
#[path = "../cutting_unknown_row.rs"]
mod f0_cutting_unknown_row;
