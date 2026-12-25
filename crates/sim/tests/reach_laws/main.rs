//! The `reach_laws` suite of `camcraft-sim` (#3188): the rapid, plunge, reach and pose laws of the verifier.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory suite", #919); each
//! module keeps its own provenance and Gate map.

mod axis_door;
mod leaning_holder;
mod envelope_lateral_rapid;
mod envelope_rapid_depth;
mod flute_reach;
mod kerf_helix;
mod kerf_reach;
mod midmove_pose;
mod midturn_hidden_backstop;
mod midturn_swept_band;
mod overhang_laws;
mod plunge_depth;
mod posed_rapids;
mod radial_rapids;
mod ramp_descents;
mod ramp_limit;
mod ramp_rest;
mod real_tip;
mod sideways_rapids;
mod stepped_holder;
mod straight_move_reach;
mod thin_stock;
mod tilt_tolerance;
mod vertical_rapid_part;
mod vertical_rapids;
