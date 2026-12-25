//! Test root: the test files d..h of `crates/app/tests`, one module each, in one test binary (#7004).
//! Provenance: our own build law (AGENTS.md "Testing"); the Cargo Book ("Cargo targets").
//! Add a new test file here, or give it its own `[[test]]` in `Cargo.toml`.

// Each file declares the shared helpers that it uses, as it did when it was a binary of its own.
#![allow(clippy::duplicate_mod)]

#[path = "../deburr_cache_stamp.rs"]
mod f0_deburr_cache_stamp;
#[path = "../deburr_chord_width.rs"]
mod f0_deburr_chord_width;
#[path = "../deburr_edge_filters.rs"]
mod f0_deburr_edge_filters;
#[path = "../deburr_links.rs"]
mod f0_deburr_links;
#[path = "../deburr_unreachable.rs"]
mod f0_deburr_unreachable;
#[path = "../deep_peck.rs"]
mod f0_deep_peck;
#[path = "../default_machine_limits.rs"]
mod f0_default_machine_limits;
#[path = "../dirty_flag.rs"]
mod f0_dirty_flag;
#[path = "../do_not_touch_adaptive.rs"]
mod f0_do_not_touch_adaptive;
#[path = "../do_not_touch_engrave.rs"]
mod f0_do_not_touch_engrave;
#[path = "../do_not_touch_face.rs"]
mod f0_do_not_touch_face;
#[path = "../do_not_touch_finish3d.rs"]
mod f0_do_not_touch_finish3d;
#[path = "../do_not_touch_project.rs"]
mod f0_do_not_touch_project;
#[path = "../docs_troubleshooting.rs"]
mod f0_docs_troubleshooting;
#[path = "../document_copy.rs"]
mod f0_document_copy;
#[path = "../doosan_dnm_a_state.rs"]
mod f0_doosan_dnm_a_state;
#[path = "../drill_prior_kinds.rs"]
mod f0_drill_prior_kinds;
#[path = "../drill_reach.rs"]
mod f0_drill_reach;
#[path = "../drill_reach_fit.rs"]
mod f0_drill_reach_fit;
#[path = "../drill_rplane.rs"]
mod f0_drill_rplane;
#[path = "../drill_undersize.rs"]
mod f0_drill_undersize;
#[path = "../drilling_axial.rs"]
mod f0_drilling_axial;
#[path = "../drilling_cross.rs"]
mod f0_drilling_cross;
#[path = "../drilling_cross_box.rs"]
mod f0_drilling_cross_box;
#[path = "../drilling_cross_holder.rs"]
mod f0_drilling_cross_holder;
#[path = "../drilling_cross_part.rs"]
mod f0_drilling_cross_part;
#[path = "../drilling_cross_rapids.rs"]
mod f0_drilling_cross_rapids;
#[path = "../drilling_cross_spindle.rs"]
mod f0_drilling_cross_spindle;
#[path = "../drilling_cross_stock.rs"]
mod f0_drilling_cross_stock;
#[path = "../drilling_detect_opposite.rs"]
mod f0_drilling_detect_opposite;
#[path = "../edge_break_bound.rs"]
mod f0_edge_break_bound;
#[path = "../edge_break_gate.rs"]
mod f0_edge_break_gate;
#[path = "../edge_volume_bound.rs"]
mod f0_edge_volume_bound;
#[path = "../edm_conditions.rs"]
mod f0_edm_conditions;
#[path = "../edm_machine.rs"]
mod f0_edm_machine;
#[path = "../engrave_law.rs"]
mod f0_engrave_law;
#[path = "../equal_steps.rs"]
mod f0_equal_steps;
#[path = "../explain_option.rs"]
mod f0_explain_option;
#[path = "../face_air.rs"]
mod f0_face_air;
#[path = "../face_blend.rs"]
mod f0_face_blend;
#[path = "../face_finish_beside_stock.rs"]
mod f0_face_finish_beside_stock;
#[path = "../face_finish_plane.rs"]
mod f0_face_finish_plane;
#[path = "../face_holes.rs"]
mod f0_face_holes;
#[path = "../face_holes_below_cut.rs"]
mod f0_face_holes_below_cut;
#[path = "../face_origin.rs"]
mod f0_face_origin;
#[path = "../face_pass_start.rs"]
mod f0_face_pass_start;
#[path = "../face_rim_hole.rs"]
mod f0_face_rim_hole;
#[path = "../face_start_exit.rs"]
mod f0_face_start_exit;
#[path = "../face_stock_edge.rs"]
mod f0_face_stock_edge;
#[path = "../feature.rs"]
mod f0_feature;
#[path = "../feature_edge_g1_join.rs"]
mod f0_feature_edge_g1_join;
#[path = "../feature_pick.rs"]
mod f0_feature_pick;
#[path = "../feature_pick_wire.rs"]
mod f0_feature_pick_wire;
#[path = "../fidelity_copies.rs"]
mod f0_fidelity_copies;
#[path = "../fine_bore_cycle.rs"]
mod f0_fine_bore_cycle;
#[path = "../finish3d_bent_chords.rs"]
mod f0_finish3d_bent_chords;
#[path = "../finish3d_direction.rs"]
mod f0_finish3d_direction;
#[path = "../finish3d_holder_tilt.rs"]
mod f0_finish3d_holder_tilt;
#[path = "../finish3d_hop_height.rs"]
mod f0_finish3d_hop_height;
#[path = "../finish3d_one_piece.rs"]
mod f0_finish3d_one_piece;
#[path = "../finish3d_pass_start.rs"]
mod f0_finish3d_pass_start;
#[path = "../finish3d_roof_chords.rs"]
mod f0_finish3d_roof_chords;
#[path = "../finish3d_stock_to_leave.rs"]
mod f0_finish3d_stock_to_leave;
#[path = "../finish3d_stock_to_leave_doc.rs"]
mod f0_finish3d_stock_to_leave_doc;
#[path = "../first_4axis_part_right_side.rs"]
mod f0_first_4axis_part_right_side;
#[path = "../first_traverse.rs"]
mod f0_first_traverse;
#[path = "../first_traverse_mill_turn.rs"]
mod f0_first_traverse_mill_turn;
#[path = "../first_traverse_posed.rs"]
mod f0_first_traverse_posed;
#[path = "../first_traverse_post_edit.rs"]
mod f0_first_traverse_post_edit;
#[path = "../first_traverse_rotary.rs"]
mod f0_first_traverse_rotary;
#[path = "../first_traverse_rotary_mill_turn.rs"]
mod f0_first_traverse_rotary_mill_turn;
#[path = "../first_traverse_table.rs"]
mod f0_first_traverse_table;
#[path = "../first_traverse_table_tilt.rs"]
mod f0_first_traverse_table_tilt;
#[path = "../first_traverse_trunnion.rs"]
mod f0_first_traverse_trunnion;
#[path = "../fixture_clearance_7223.rs"]
mod f0_fixture_clearance_7223;
#[path = "../fixture_clearance_pattern_7223.rs"]
mod f0_fixture_clearance_pattern_7223;
#[path = "../fixture_keys_lenient.rs"]
mod f0_fixture_keys_lenient;
#[path = "../fixture_law_gaps.rs"]
mod f0_fixture_law_gaps;
#[path = "../fixture_library.rs"]
mod f0_fixture_library;
#[path = "../fixture_locate.rs"]
mod f0_fixture_locate;
#[path = "../fixture_locate_stock.rs"]
mod f0_fixture_locate_stock;
#[path = "../fixture_locate_stock_body.rs"]
mod f0_fixture_locate_stock_body;
#[path = "../fixture_locate_stock_cylinder.rs"]
mod f0_fixture_locate_stock_cylinder;
#[path = "../fixture_mesh.rs"]
mod f0_fixture_mesh;
#[path = "../fixture_mesh_posed.rs"]
mod f0_fixture_mesh_posed;
#[path = "../fixture_plate.rs"]
mod f0_fixture_plate;
#[path = "../fixture_plate_detect.rs"]
mod f0_fixture_plate_detect;
#[path = "../fixture_plate_followups.rs"]
mod f0_fixture_plate_followups;
#[path = "../fixture_plate_riders.rs"]
mod f0_fixture_plate_riders;
#[path = "../fixture_profile_collision.rs"]
mod f0_fixture_profile_collision;
#[path = "../fixture_profiles.rs"]
mod f0_fixture_profiles;
#[path = "../fixture_route.rs"]
mod f0_fixture_route;
#[path = "../fixture_smoothing.rs"]
mod f0_fixture_smoothing;
#[path = "../fixture_stack.rs"]
mod f0_fixture_stack;
#[path = "../fixture_step_library.rs"]
mod f0_fixture_step_library;
#[path = "../fixture_turn.rs"]
mod f0_fixture_turn;
#[path = "../fixture_ux.rs"]
mod f0_fixture_ux;
#[path = "../fixtures.rs"]
mod f0_fixtures;
#[path = "../float_roundtrip.rs"]
mod f0_float_roundtrip;
#[path = "../floor_stock_recipe_base.rs"]
mod f0_floor_stock_recipe_base;
#[path = "../flute_reach.rs"]
mod f0_flute_reach;
#[path = "../folder_lists.rs"]
mod f0_folder_lists;
#[path = "../fourth_axis_pose.rs"]
mod f0_fourth_axis_pose;
#[path = "../g_edm_post.rs"]
mod f0_g_edm_post;
#[path = "../generate_staged.rs"]
mod f0_generate_staged;
#[path = "../generation_progress.rs"]
mod f0_generation_progress;
#[path = "../golden_cl.rs"]
mod f0_golden_cl;
#[path = "../grblhal_post.rs"]
mod f0_grblhal_post;
#[path = "../guide_multiaxis_refusal.rs"]
mod f0_guide_multiaxis_refusal;
#[path = "../haas_machines.rs"]
mod f0_haas_machines;
#[path = "../heights.rs"]
mod f0_heights;
#[path = "../heights_fixtures.rs"]
mod f0_heights_fixtures;
#[path = "../heights_selection.rs"]
mod f0_heights_selection;
#[path = "../holder_library.rs"]
mod f0_holder_library;
#[path = "../holder_reference.rs"]
mod f0_holder_reference;
#[path = "../hole_feed_rating.rs"]
mod f0_hole_feed_rating;
#[path = "../hole_kind_pick_door.rs"]
mod f0_hole_kind_pick_door;
#[path = "../hole_wall_flats.rs"]
mod f0_hole_wall_flats;
#[path = "../hole_wall_pins.rs"]
mod f0_hole_wall_pins;
