//! A common translation of a model. Split out of
//! `rotary_stated_axis.rs` (#7472, the 400-line law).
//! Provenance: our own test helper.

use camcraft_app::geometry::{Point3, Triangle};

/// Every vertex of `facets` moved by `off`: a common model or WCS
/// translation (the review of PR #3674).
pub(super) fn moved(facets: &[Triangle], off: [f64; 3]) -> Vec<Triangle> {
    let at = |p: Point3| Point3::new(p.x + off[0], p.y + off[1], p.z + off[2]);
    facets
        .iter()
        .map(|t| Triangle::new(at(t.a), at(t.b), at(t.c)))
        .collect()
}
