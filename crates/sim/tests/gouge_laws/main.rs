//! The `gouge_laws` suite of `camcraft-sim` (#3188): the gouge, crossing, boundary, undercut and avoid laws of the verifier.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

mod boundary_arc_planes;
mod boundary_arc_walls;
mod boundary_walls;
mod coarse_collision;
mod corner_relief;
mod crossing_buckets;
mod crossing_descent_depth;
mod crossing_helix_depth;
mod crossing_helix_margin;
mod crossing_helix_near_end;
mod crossing_joint;
mod crossing_open_centerline;
mod crossing_retrace;
mod crossing_tangent_rings;
mod crossing_touch;
mod envelope_gouge_span;
mod failed_slice;
mod gouge_overcut;
mod envelope_unjudged;
mod hidden_rest_tangent_rib;
mod meridian_cutters;
mod model_excess;
mod posed_bullnose_swing;
mod posed_flat_gouge;
mod posed_rim_dip;
mod solid_rotary_unjudged;
mod undercut_dovetail;
mod undercut_laws;
mod verify_avoid;
mod verify_avoid_undercut;
mod wall_refine;
mod wall_slack;
