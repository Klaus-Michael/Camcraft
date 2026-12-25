//! The box and bar stock fixtures, moved verbatim out of `setup_align_multiaxis.rs` (the 400-line
//! law).
//!
//! Provenance: our own test fixture; no vendor material.

use super::*;

pub(super) fn box_stock(dx: f64, dy: f64, dz: f64, z: f64) -> (StockShape, Location) {
    (StockShape::Box { dx, dy, dz }, Location { pos: Point3::new(0.0, 0.0, z), rot: IDENTITY_Q })
}

pub(super) fn cyl_stock(diameter: f64, height: f64, pos: Point3, rot: [f64; 4]) -> (StockShape, Location) {
    (StockShape::Cylinder { diameter, height }, Location { pos, rot })
}
