//! Domain suite `entry_links` of camcraft-motion (#3189): entries, ramps, level links, cut levels and pass starts.
//! Provenance: Cargo's directory-suite layout; each module is a former flat suite and keeps its own
//! header and coverage paragraph, which the gate reads through this file.

#[path = "../common/mod.rs"]
mod common;

mod entry_approach;
mod entry_arc;
mod contour_arc_transition_depth;
mod contour_bore_arc_depth;
mod contour_dive_column_depth;
mod contour_lead_height_ridge;
mod contour_lead_out_depth;
mod contour_avoid_blocked_ring;
mod contour_avoid_corner_rest;
mod contour_avoid_open_depth;
mod contour_avoid_ring_depth;
mod contour_avoid_ring_start;
mod contour_tab_beside_avoid;
mod contour_tab_beside_avoid_notes;
mod contour_tab_blend_depth;
mod contour_tab_blend_ramp;
mod contour_tab_lead_depth;
mod contour_stay_down_closed;
mod entry_ramp_angle;
mod equal_steps;
mod feed_start;
mod ladder_solid_starts;
mod level_entry_clearance;
mod level_links;
mod offset_picks;
mod pass_start_engagement;
mod pass_start_levels;
mod pocket_island_levels;
mod refusal_ghost;
mod no_room_dive;
mod stand_in_dive;
mod top_z_level;
mod top_z_stock_over;
mod vertical_arc_entry;
mod wall_arc_rapid_stop;
mod xy_arc_entry;
