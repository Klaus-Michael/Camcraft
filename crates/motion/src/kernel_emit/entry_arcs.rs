//! The exact arcs of an entry as G2/G3 moves (#7438, #4895 step a7): each arc of `Entry::arcs()` is one move, checked against the kernel's arc and the proved polyline it replaces within the fit tolerance of design 4.6.
//! Provenance: helical interpolation G2/G3 of RS-274 / ISO 6983 (G17: an arc in XY with Z linear in the sweep); the chord sagitta `r (1 - cos(d / 2))` of plane geometry; design `docs/design/path-kernel-k0-rev3.md` 4.6 (fit tolerance 0.005).
//!
//! Two checks, both exact bounds (no sampling):
//! - the polyline that the entry stage proved (the helix and flat circle
//!   samples) runs along the arcs: each point is on its arc within the fit
//!   tolerance, the points go forward from arc to arc, every arc end is
//!   reached, and each chord's sagitta plus its point error is within the
//!   tolerance - so the arc never leaves the chords by more than that;
//! - each move as the path reads it (its lattice centre, radius and sweep,
//!   Z linear in the sweep) is within the tolerance of its exact arc.
//!
//! A move that the builder writes as a straight line (an arc under the arc
//! floor) is refused by name: an entry arc is never a silent chord.

use super::{ENTRY_ARC_CHORD, ENTRY_ARC_FIT};
use crate::cl::{ArcPlane, Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use camcraft_pathkernel::entry::EntryArc;
use std::f64::consts::{PI, TAU};

/// The fit tolerance (mm): design 4.6 ("the fit tolerance 0.005") and
/// #7438 ("fitted within 0.005 mm of the kernel's arcs").
pub(super) const ENTRY_FIT_TOL: f64 = 0.005;

/// `a <= b`, false when either is NaN: each check of this file fails closed.
fn at_most(a: f64, b: f64) -> bool {
    matches!(a.partial_cmp(&b), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal))
}

/// `a > b`, false when either is NaN.
fn above(a: f64, b: f64) -> bool {
    matches!(a.partial_cmp(&b), Some(std::cmp::Ordering::Greater))
}

/// One exact arc: centre, radius, start angle, signed sweep (positive is
/// counter-clockwise, G3) and the Z (or plan depth) at its two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ArcSpec {
    pub(super) c: Point2,
    pub(super) r: f64,
    pub(super) a0: f64,
    pub(super) sweep: f64,
    pub(super) z0: f64,
    pub(super) z1: f64,
}

impl ArcSpec {
    /// The kernel arc, with its depths moved by `dz` (0 for plan depths,
    /// the Z of the plane origin for setup Z).
    pub(super) fn of(a: &EntryArc, dz: f64) -> Self {
        Self { c: a.centre(), r: a.radius(), a0: a.start_angle(), sweep: a.sweep(), z0: a.start_depth() + dz, z1: a.end_depth() + dz }
    }
    /// The fit arc of the fit stage, with its depths moved by `dz` (#7613).
    pub(super) fn of_fit(a: &camcraft_pathkernel::fit::FitArc, dz: f64) -> Self {
        Self { c: a.centre(), r: a.radius(), a0: a.start_angle(), sweep: a.sweep(), z0: a.start_depth() + dz, z1: a.end_depth() + dz }
    }
    /// A helical arc (its Z changes), as against a flat one.
    pub(super) fn helical(&self) -> bool {
        self.z0 != self.z1
    }
    fn point(&self, t: f64) -> (Point2, f64) {
        let a = self.a0 + self.sweep * t;
        // The end depth is exact, as the kernel's own `EntryArc::point`.
        let z = if t >= 1.0 { self.z1 } else { self.z0 + (self.z1 - self.z0) * t };
        (Point2::new(self.c.x + self.r * a.cos(), self.c.y + self.r * a.sin()), z)
    }
    /// The length of the arc in the plane.
    fn span(&self) -> f64 {
        self.r * self.sweep.abs()
    }
    /// The fraction of the arc nearest `q` by its angle (not clamped) and
    /// the distance of `q` to the arc point at that fraction (clamped).
    /// `None` for an arc that is not one finite part of a turn.
    fn param(&self, q: (Point2, f64)) -> Option<(f64, f64)> {
        let ok = [self.c.x, self.c.y, self.r, self.a0, self.sweep, self.z0, self.z1, q.0.x, q.0.y, q.1].iter().all(|v| v.is_finite());
        if !ok || !above(self.r, 0.0) || !above(self.sweep.abs(), 0.0) || !above(TAU, self.sweep.abs()) {
            return None;
        }
        let ang = (q.0.y - self.c.y).atan2(q.0.x - self.c.x);
        let mid = self.a0 + 0.5 * self.sweep;
        let delta = (ang - mid + PI).rem_euclid(TAU) - PI;
        let t = 0.5 + delta / self.sweep;
        let (p, z) = self.point(t.clamp(0.0, 1.0));
        let err = (q.0.x - p.x).hypot(q.0.y - p.y).hypot(q.1 - z);
        err.is_finite().then_some((t, err))
    }
}

/// Checks that the polyline `pts` (its first point is the start of the
/// first arc) runs along `arcs` within [`ENTRY_FIT_TOL`]: the arcs replace
/// it only where they stay that close to what the entry stage proved.
pub(super) fn polyline_fits(arcs: &[ArcSpec], pts: &[(Point2, f64)]) -> Result<(), &'static str> {
    let Some(mut arc) = arcs.first() else {
        return Err(ENTRY_ARC_FIT);
    };
    let (mut k, mut t_prev, mut e_prev) = (0usize, 0.0f64, 0.0f64);
    let mut prev = arc.point(0.0);
    for &q in pts {
        loop {
            let slack = ENTRY_FIT_TOL / arc.span();
            match arc.param(q) {
                Some((t, e)) if e <= ENTRY_FIT_TOL && t >= t_prev - slack => {
                    // The chord from the last point: its sagitta on this arc.
                    let dth = (t.clamp(0.0, 1.0) - t_prev.clamp(0.0, 1.0)).abs() * arc.sweep.abs();
                    let dev = e_prev.max(e) + arc.r * (1.0 - (0.5 * dth).cos());
                    if !(at_most(dth, PI) && at_most(dev, ENTRY_FIT_TOL)) {
                        return Err(ENTRY_ARC_FIT);
                    }
                    (t_prev, e_prev, prev) = (t, e, q);
                    break;
                }
                _ => {
                    // On to the next arc only from the end of this one.
                    let Some(next) = arcs.get(k.saturating_add(1)) else {
                        return Err(ENTRY_ARC_FIT);
                    };
                    if !at_most((1.0 - t_prev) * arc.span(), ENTRY_FIT_TOL) {
                        return Err(ENTRY_ARC_FIT);
                    }
                    // The last point, measured again on the next arc.
                    (k, arc) = (k.saturating_add(1), next);
                    match arc.param(prev) {
                        Some((t, e)) if e <= ENTRY_FIT_TOL => (t_prev, e_prev) = (t, e),
                        _ => return Err(ENTRY_ARC_FIT),
                    }
                }
            }
        }
    }
    // The polyline ends at the end of the last arc.
    if k.saturating_add(1) == arcs.len() && (1.0 - t_prev) * arc.span() <= ENTRY_FIT_TOL { Ok(()) } else { Err(ENTRY_ARC_FIT) }
}

/// An upper bound (mm) of the distance between the move `m`, as the path
/// reads it, and the exact arc `a` (setup XYZ), at each fraction of the
/// sweep: `|c' - c| + |rho - r| + r |theta' - theta| + |z' - z|`, each term
/// at its worst end (all are linear in the fraction or bounded by the two
/// ends). `None` for a move that is not one XY arc.
pub(super) fn move_error(m: &Move, a: &ArcSpec) -> Option<f64> {
    let arc = m.arc.filter(|x| x.plane == ArcPlane::Xy)?;
    // Each value finite first: `f64::max` drops a NaN operand, so a NaN
    // would otherwise leave a finite bound.
    let values = [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z, arc.center.x, arc.center.y, a.c.x, a.c.y, a.r, a.a0, a.sweep, a.z0, a.z1];
    if !values.iter().all(|v| v.is_finite()) {
        return None;
    }
    let (_, d) = arc.radius_sweep(m.from, m.to);
    if !above(d, 0.0) {
        return None;
    }
    let c = arc.center;
    let (ra, rb) = ((m.from.x - c.x).hypot(m.from.y - c.y), (m.to.x - c.x).hypot(m.to.y - c.y));
    let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
    let da0 = (a0 - a.a0 + PI).rem_euclid(TAU) - PI;
    let da1 = da0 + if arc.ccw { d } else { -d } - a.sweep;
    let bound = (c.x - a.c.x).hypot(c.y - a.c.y)
        + (ra - a.r).abs().max((rb - a.r).abs())
        + a.r * da0.abs().max(da1.abs())
        + (m.from.z - a.z0).abs().max((m.to.z - a.z1).abs());
    bound.is_finite().then_some(bound)
}

/// Pushes the exact arc `a` (setup XYZ, starting where the tool stands) as
/// one G2/G3 move at `rate`, and checks the move that the path holds.
pub(super) fn push(b: &mut PathBuilder, a: &ArcSpec, rate: f64) -> Result<(), &'static str> {
    let (end, z) = a.point(1.0);
    let before = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(end.x, end.y, z), Some(rate), a.c, a.sweep > 0.0);
    let m = match b.moves() {
        ms if ms.len() > before => ms.last().copied(),
        _ => None,
    };
    let Some(m) = m.filter(|m| m.arc.is_some()) else {
        return Err(ENTRY_ARC_CHORD);
    };
    match move_error(&m, a) {
        Some(e) if e <= ENTRY_FIT_TOL => Ok(()),
        _ => Err(ENTRY_ARC_FIT),
    }
}
