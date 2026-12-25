//! The axial extent reads of Rotary Guided (#6461): a point's station
//! along the axis, a mesh's axial span, and the largest radius over a
//! stretch of stations. Moved out of `rotary_guided` unchanged (#6762
//! part 2) so the kernel file stays under 400 lines as the lead and the
//! keep-out wiring grow it.
//!
//! Provenance: our own code (#6461); no vendor material consulted.

use crate::geometry::{Point3, Triangle};

use super::axis::Axis;
use super::rotary_flow_unwrap;

/// The station of `q` along the axis.
pub(super) fn along(ax: &Axis, q: Point3) -> f64 {
    (q - ax.origin).dot(ax.dir)
}

/// The axial span of a mesh's vertices, when it has one.
pub(super) fn span(ax: &Axis, t: &[Triangle]) -> Option<(f64, f64)> {
    let (lo, hi) = t
        .iter()
        .flat_map(|f| [f.a, f.b, f.c])
        .map(|q| along(ax, q))
        .filter(|s| s.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s), h.max(s)));
    (lo <= hi).then_some((lo, hi))
}

/// The largest vertex radius of the facets whose axial span meets
/// `[a, b]`.
pub(super) fn radius_within(ax: &Axis, facets: &[Triangle], a: f64, b: f64) -> f64 {
    let mut out = 0.0f64;
    for f in facets {
        let s = [along(ax, f.a), along(ax, f.b), along(ax, f.c)];
        if s.iter().copied().fold(f64::INFINITY, f64::min) > b || s.iter().copied().fold(f64::NEG_INFINITY, f64::max) < a {
            continue;
        }
        out = out.max(rotary_flow_unwrap::mesh_radius(ax, std::slice::from_ref(f)));
    }
    out
}
