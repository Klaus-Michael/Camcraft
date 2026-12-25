//! Domain suite `machining2d` of camcraft-motion (#3189): 2D Pocket, Face, rest machining, corner blends and the headless binary.
//! Provenance: Cargo's directory-suite layout; each module is a former flat suite and keeps its own
//! header and coverage paragraph, which the gate reads through this file.

#[path = "../common/mod.rs"]
mod common;

mod arc_floor_sites;
mod arc_touch_bound;
mod closed_parts;
mod corner_arc_radius;
mod corner_blend;
mod corner_blend_arc;
mod corner_blend_arc_contour;
mod corner_relief;
mod face_blend;
mod face_concave_holes;
mod face_field_say;
mod face_holes;
mod face_keep;
mod face_keep_swept;
mod face_stage;
mod face_start_exit;
mod generation_cancel_2d;
mod golden_undercut;
mod headless_bin;
mod machining2d;
mod narrow_piece;
mod overhang_2d;
mod pocket_counter_touch;
mod pocket_ramp_default;
mod pocket_retract_feed;
mod pocket_wall_finish;
mod pocket_wall_finish_levels;
mod rest2d;
mod rest_corner_relief;
mod rest_previous;
mod rest_relief;
mod rest_zigzag;
mod rest_zigzag_pins;
mod second_dive_carried_hop;
mod slot_full_width;
mod tiny_step;
