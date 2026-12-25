//! The column top's tangent root on an edge oblique to the axis (#7857).
//! Every prism fixture has `ca = 0` on its deciding edges, so the sign of
//! the tangent root `ws` had no pin. Here the edge climbs with `w`.
//!
//! Provenance: our own fixture, worked by hand; no vendor material.

use super::rotary_side_column::column_top;
use crate::geometry::Point3;

/// The edge (-5, 1, 0) -> (5, 1, 10), A line `d = X`, radial `u = Y`,
/// drop `m = Z`, `r = 3`: the edge's `a = w + 5`, so the top is
/// `w + 5 + sqrt(9 - w^2)`, largest at `w = 3 / sqrt 2` (value
/// `5 + 3 sqrt 2`); the end of the span (`w = 3`) only reaches 8. The
/// other two edges of the facet reach 6.708 at most or stand outside the
/// column.
#[test]
fn the_tangent_root_on_an_oblique_edge_is_the_top() {
    let v = [Point3::new(-5.0, 1.0, 0.0), Point3::new(5.0, 1.0, 10.0), Point3::new(-5.0, 1.0, -10.0)];
    let (d, u, m) = (Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 1.0));
    let (top, at) = column_top(v, Point3::ZERO, u, m, d, 0.0, 3.0).expect("the edge meets the column");
    let want = 5.0 + 3.0 * 2f64.sqrt();
    assert!((top - want).abs() < 1e-9, "top {top} != {want}");
    // The meeting point is on the edge at w = 3 / sqrt 2.
    assert!((at.x - 3.0 / 2f64.sqrt()).abs() < 1e-9 && (at.z - (at.x + 5.0)).abs() < 1e-9, "{at:?}");
}
