//! The vertex finder of the work-turn scene tests, moved verbatim out of
//! `sim_work_turn.rs` (the 400-line law).
//!
//! Provenance: our own test helper; no vendor material.

/// A part that holds a vertex within `tol` of `p`.
pub(super) fn part_near(parts: &[crate::viewport::GpuPart], p: [f64; 3], tol: f32) -> bool {
    parts.iter().any(|g| {
        g.verts.iter().any(|v| v.iter().zip(p).all(|(a, b)| (f64::from(*a) - b).abs() < f64::from(tol)))
    })
}
