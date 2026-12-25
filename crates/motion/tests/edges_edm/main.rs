//! Domain suite `edges_edm` of camcraft-motion (#3189): Chamfer, V-carve and the EDM kernels (wire fans, sinker outlines).
//! Provenance: Cargo's directory-suite layout; each module is a former flat suite and keeps its own
//! header and coverage paragraph, which the gate reads through this file.

// #5371: the shape-mask helper (#1768), for the chamfer cone's footprint.
#[path = "../common/mod.rs"]
mod common;

mod chamfer_band_span;
mod chamfer_circular;
mod chamfer_cone_mask;
mod chamfer_minimum_radius;
mod chamfer_open_body;
mod chamfer_open_lifted;
mod chamfer_open_refusals;
mod chamfer_retract_entry;
mod sinker_outline;
mod v_carve;
mod v_carve_stepover;
mod wire_fans;
