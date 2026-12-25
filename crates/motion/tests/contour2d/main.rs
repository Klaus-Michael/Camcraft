//! Domain suite `contour2d` of camcraft-motion (#3189): 2D Contour: sides, starts, tabs, whole-model outlines, arcs and compensation.
//! Provenance: Cargo's directory-suite layout; each module is a former flat suite and keeps its own
//! header and coverage paragraph, which the gate reads through this file.

#[path = "../common/mod.rs"]
mod common;

mod arc_pieces;
mod arc_turn_kinds;
mod arcs;
mod climb_direction;
mod contour_arc_lead_ramp;
mod contour_auto_side;
mod contour_blend_arc;
mod contour_blend_pair;
mod contour_blend_ramp;
mod contour_bore_standin_rapid;
mod contour_dive_stock;
mod contour_finish_bands;
mod contour_finish_each;
mod contour_finish_helix;
mod contour_finish_rings_runs;
mod contour_finish_whole;
mod contour_inside_ramp;
mod contour_keep_down_casting;
mod contour_later_entry;
mod contour_ramp_uncut;
mod contour_outside_floor;
mod contour_part_gap;
mod contour_start;
mod contour_start_comp;
mod contour_tab_at;
mod contour_tab_band;
mod contour_tab_bridge;
mod contour_tab_depth;
mod contour_tab_entry;
mod contour_tab_height;
mod contour_tab_lead;
mod contour_tab_necks;
mod contour_tab_necks_leads;
mod contour_tab_necks_notes;
mod contour_tab_pick_lead;
mod contour_tab_ride;
mod contour_tabs;
mod contour_unreadable_section;
mod contour_whole;
mod contour_whole_new_outline;
mod contour_whole_no_floor;
mod contour_whole_owed;
mod contour_whole_stock_start;
mod contour_whole_strip;
mod control_comp;
mod lead_room;
mod open_comp;
mod seam_arc_lead;
mod wear_comp;
