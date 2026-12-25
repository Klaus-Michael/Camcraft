//! Domain suite `multiaxis` of camcraft-motion (#3189): multi-axis and rotary paths (the slow pivot5d and flow suites stay binaries of their own).
//! Provenance: Cargo's directory-suite layout; each module is a former flat suite and keeps its own
//! header and coverage paragraph, which the gate reads through this file.

mod base_notes;
mod deburr_loop_credit;
mod multiaxis;
mod multiaxis_avoid;
mod multiaxis_rough;
mod rotary;
mod rotary_adaptive;
mod rotary_contour_x;
mod rotary_coverage;
mod rotary_dflat;
mod rotary_leave;
mod rotary_leave_avoid;
mod rotary_links;
mod rotary_offset;
mod rotary_offset_allowance;
mod rotary_parallel_stepdown;
mod rotary_parallel_stepdown_avoid;
mod rotary_parallel_stepdown_wall;
mod rotary_uncut;
mod rotary_uncut_flat;
mod rotary_uncut_v;
mod rotary_seam_cut;
mod rotary_tangent_lead;
mod rotary_zigzag_rings;
mod ruling;
mod swarf_between_ends;
mod swarf_pose_continuity;
mod swarf_rapids;
mod swarf_reentry;
mod swarf_refused;
mod swarf_ruled_flank;
mod swarf_tube_posts;
mod swarf_twisted;
mod swarf_twisted_sweep;
