//! The flat Circular's ring polygon and its cut as true arcs (#1558, #3109),
//! moved out of `circular.rs` to keep each file within its size limit.
//!
//! Provenance: our own ring law over standard circular interpolation
//! (RS-274 G2/G3); no vendor material consulted.

use std::f64::consts::PI;

use crate::geo2d::Point2;
use crate::ring_zig::MIN_ARC_CHORD;

use super::super::arcs::Seg;
use super::ring_chords;

/// The ring's closed circle as a polygon of [`ring_chords`] chords,
/// CCW for climb, starting at vertex `phase` (#3109: a later ring's
/// helix starts clear of earlier ones; 0 is the +X vertex), the
/// start pushed once more so the circuit joins
/// (trace's closure law - an unclosed ring would leave its own width
/// uncut at the seam). The polygon is what the descents (the ramp
/// along the first cut, the links) walk; the cut itself rides
/// [`ring_walk`]'s true arcs; `tol` is the chord budget (#3756): the
/// flat paths pass `ARC_FIT_TOL`, a bore passes its operation
/// tolerance so its rings size by the stock, as on `main`.
pub(crate) fn ring_loop(center: Point2, rho: f64, climb: bool, phase: usize, tol: f64) -> Vec<Point2> {
    let n = ring_chords(rho, tol);
    let mut pts: Vec<Point2> = Vec::with_capacity(n + 1);
    for k in phase..phase.saturating_add(n) {
        let j = k % n;
        let (cs, sn) = if j == 0 {
            (1.0, 0.0)
        } else if j * 2 == n {
            (-1.0, 0.0)
        } else {
            let t = if climb {
                PI * 2.0 * j as f64 / n as f64
            } else {
                -PI * 2.0 * j as f64 / n as f64
            };
            (t.cos(), t.sin())
        };
        pts.push(Point2::new(center.x + rho * cs, center.y + rho * sn));
    }
    if let Some(&s) = pts.first() {
        pts.push(s);
    }
    pts
}

/// The ring's cut as two half-turn arcs about `center` (#1558): from
/// the polygon's start to its opposite vertex, then home - G3 for
/// climb, G2 otherwise, the same travel as the polygon. Two halves,
/// because a full circle has no sweep `push_arc` can tell from none.
/// A ring whose half-turn chord (its diameter) is under
/// [`MIN_ARC_CHORD`] walks its polygon instead: a post could round the
/// arc's ends together and a control would cut a full circle.
pub(crate) fn ring_walk(center: Point2, ring: &[Point2], climb: bool) -> Vec<Seg> {
    let n = ring.len().saturating_sub(1);
    let wide = ring.first().is_some_and(|p| 2.0 * (p.x - center.x).hypot(p.y - center.y) >= MIN_ARC_CHORD);
    match (ring.get(n / 2), ring.last()) {
        (Some(&half), Some(&home)) if n >= 2 && wide => vec![
            Seg::Arc { center, ccw: climb, to: half },
            Seg::Arc { center, ccw: climb, to: home },
        ],
        _ => vec![Seg::Line(ring.get(1..).unwrap_or(&[]).to_vec())],
    }
}
