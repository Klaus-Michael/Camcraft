//! The stay-down ramp (or helix) along a contour ring, from one level to
//! the next (`contour_link::push_stay`). #8330: it runs along the path
//! that the level above cut. Where Blend turns rounded that path, stock
//! stands in the inside corners, so a ramp along the sharp ring would cut
//! that stock deeper than one stepdown. Provenance: standard ramp along
//! the profile of published CAM practice; RS-274 / ISO 6983 linear feeds
//! and helical G2/G3 (an arc with a Z word). No vendor material.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arcs::Seg;
use super::contour::ContourParams;
use super::contour_link::ramp_laps;
use super::lead_ext::{length, push_lead_down};
use super::ring::dist;

/// The ring of a stay-down descent: the planned polyline `poly` from the
/// seam, and `walk`, the pass that every level cuts along it.
#[derive(Clone, Copy)]
pub(super) struct StayRing<'a> {
    poly: &'a [Point2],
    walk: &'a [Seg],
    /// `walk` leaves the vertices of `poly`: at least one corner is rounded.
    rounded: bool,
}

impl<'a> StayRing<'a> {
    pub(super) fn new(poly: &'a [Point2], walk: &'a [Seg]) -> Self {
        // The arc fit ends every piece on a vertex, in ring order; only a
        // corner arc ends between them.
        let mut left = poly.iter();
        let mut on_vertex = |q: &Point2| left.any(|v| v == q);
        let rounded = !walk.iter().all(|s| match s {
            Seg::Line(qs) => qs.iter().all(&mut on_vertex),
            Seg::Arc { to, .. } => on_vertex(to),
        });
        Self { poly, walk, rounded }
    }

    /// The length of one lap of the descent.
    pub(super) fn len(&self) -> f64 {
        match self.poly.first() {
            Some(&seam) if self.rounded => length(seam, self.walk),
            _ => self.poly.windows(2).map(|w| dist(w[0], w[1])).sum(),
        }
    }

    /// The laps of a descent by `dz` that `plan_links` planned with
    /// `planned` laps of the sharp ring. A rounded ring is shorter, so a
    /// ramp can need more laps to hold its angle; `None` when it needs too
    /// many. A helix keeps its laps: the pitch gives them, not the length.
    pub(super) fn laps(&self, p: &ContourParams, planned: usize, dz: f64) -> Option<usize> {
        let arm = p.links.arm(p.entry);
        let ramps = arm == Entry3D::Ramp || arm == Entry3D::Plunge && !p.links.approach.center_cutting;
        if !(self.rounded && ramps) {
            return Some(planned);
        }
        ramp_laps(self.len(), dz, p.links.ramp_angle).map(|n| n.max(planned))
    }

    /// Descend from the seam at `z_from`, `laps` times around the ring, to
    /// `z_to` exactly at the seam, Z linear in the length. Every feed point
    /// lies on the path that the level law proved.
    pub(super) fn push(&self, b: &mut PathBuilder, laps: usize, z_from: f64, z_to: f64, feed: f64) {
        if !self.rounded {
            push_ramp(b, self.poly, laps, z_from, z_to, feed);
            return;
        }
        let mut top = z_from;
        for lap in 1..=laps {
            let z = if lap == laps { z_to } else { z_from - (z_from - z_to) * (lap as f64 / laps as f64) };
            push_lead_down(b, self.walk, top, z, feed);
            top = z;
        }
    }
}

/// The ramp on the closed polyline `poly`, from its seam `poly[0]`.
fn push_ramp(b: &mut PathBuilder, poly: &[Point2], laps: usize, z_from: f64, z_to: f64, feed: f64) {
    let n = poly.len();
    if n < 2 {
        return;
    }
    let lap_len: f64 = poly.windows(2).map(|w| dist(w[0], w[1])).sum();
    let total = lap_len * laps as f64;
    if !(total.is_finite() && total > 0.0) {
        return;
    }
    let mut s = 0.0;
    for lap in 0..laps {
        for (k, w) in poly.windows(2).enumerate() {
            s += dist(w[0], w[1]);
            let last = lap + 1 == laps && k + 2 == n;
            let z = if last { z_to } else { z_from - (z_from - z_to) * (s / total) };
            b.push(MoveKind::Feed, Point3::new(w[1].x, w[1].y, z), Some(feed));
        }
    }
}
