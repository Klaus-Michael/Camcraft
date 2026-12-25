//! camcraft-geometry - the first crate out of the M4.1 ladder (R1,
//! docs/M4.1-CRATE-SPLIT.md). The module tree mirrors the old
//! `camcraft_app::{geometry, geo2d}` paths on purpose: nothing inside
//! these files had to be re-pathed, and the app re-exports the whole
//! tree so UI and integration paths compile untouched.
//!
//! What is NOT here, and why: the import facade
//! (the design note keeps that seam in app; since #3639 the STL and OBJ
//! readers are here, in `mesh_read`; since #917 the STEP and
//! Solidcraft meshing through the solidcore kernel is here, in `step` and
//! `solidcraft`) and the flecs singleton glue for units (crate::units in
//! app - the enum itself moved to geometry::units at R0).
//!
//! Provenance: our own domain model, specced from public computational-
//! geometry literature, RS-274 unit conventions and general CAD/CAM
//! practice; the 2D offsets/booleans ride clipper2-rust (BSL, notice in
//! assets/ui/LICENSES.md). Law: no ECS, no world, no schema - the
//! crate-boundary proof the R0 map was drawn to enable.

pub mod geometry;
pub mod geo2d;
// #3195: hole patterns from numbers (point list, line, grid, bolt circle).
pub mod hole_pattern;

pub mod boundary_chains;
pub mod drawing;
pub mod dxf;
pub mod dxf_profile;
mod dxf_profile_units;
pub mod nesting;
pub mod profile_derive;
pub mod profile_mesh;
pub mod sketch_chains;
pub mod wire_round_profile;
pub mod die_opening;
pub mod solidcraft;
// #3915: the SolidCraft face names beside an imported mesh.
pub mod source_faces;
// #6594: the B-rep faces and edges behind a STEP mesh.
pub mod brep_faces;
// #6594 S3a: the exact B-rep edges under a chain of feature edges.
pub mod brep_edge_match;
// #6594 S3a part 2: level exact edges, and a proof that a move rides them.
pub mod level_cover;
pub mod level_edge;
mod brep_faces_check;
pub use brep_faces_check::VERTEX_SLACK_MM;
pub mod face_ranges;
#[cfg(not(target_arch = "wasm32"))]
mod kernel_import;
#[cfg(not(target_arch = "wasm32"))]
pub use kernel_import::with_user_stop;
// #3639: the STL and OBJ mesh file readers.
pub mod mesh_read;
pub mod step;
pub mod step_csys;
#[cfg(not(target_arch = "wasm32"))]
mod step_csys_read;
pub mod step_diag;
#[cfg(not(target_arch = "wasm32"))]
pub mod step_units;
pub mod sketch_data;
// #4581: move chains between layers, split a drawing of several parts.
pub mod sketch_edit;
// #3194: shapes stated by their dimensions, compiled to sketch outlines.
pub mod sketch_recipe;
// #1880: SVG drawings read as the same 2D primitives as DXF ones.
pub mod svg;
// #2679: typed text as single-line engraving strokes.
pub mod stroke_text;
// #3072: typed text in an outline font as closed shapes.
pub mod outline_text;
// #3915: picks follow their face by SolidCraft name at a re-import.
pub mod source_follow;
// #4215: chain picks follow the SolidCraft faces they join at a re-import.
pub mod source_chains;
// #6374: a modeled through thread replaced by a plain bore (pure facets).
pub mod thread_plug;
// #6374: the modeled threads a STEP import found (plain data).
pub mod thread_scan;
