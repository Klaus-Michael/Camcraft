//! Law (a)'s meeting depth of two straight descents (#7122): the line-line intersection of two chords (O'Rourke, "Computational Geometry in C", public material) and the Z of each there, and how a feed's depth is read (#8220) (split from `crossing`; structure only).

use crate::cl::Move;
use crate::geo2d::Point2;

/// How near in Z two straight descents must pass their XY meeting point
/// to share a depth there, mm (#7122): 5e-3, the verifier's own cutting
/// tolerance. Two planar chords share a depth only on one plane; a
/// descent is at one depth at each XY point, so the depth it shares with
/// another chord is the one at the point where they cross.
pub const DESCENT_DEPTH_TOL: f64 = 5e-3;

/// Below this sine of the angle between two chords their meeting point
/// is ill-conditioned along the chords (#7122), so the law keeps its
/// whole-band reading for the pair.
const MEET_SIN_MIN: f64 = 1e-3;

/// How law (a) reads a feed's depth where its chord meets another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Along {
    /// Not read: the whole-band rule decides (a vertical-plane arc, whose
    /// XY trace says nothing of its depth).
    Band,
    /// The chord is its straight move: Z is linear along it, and two such
    /// chords read their exact depths at their one meeting point (#7122).
    Line,
    /// A chord of an XY arc (#8220): the pair is no crossing only where
    /// `crossing_apart` proves the two moves apart over their whole
    /// curves.
    Arc,
}

/// The [`Along`] of each chord of `m`. `straight`: the one chord runs
/// from end to end of the move.
pub(super) fn along(m: &Move, straight: bool) -> Along {
    match m.arc {
        None if straight => Along::Line,
        Some(arc) if arc.plane.is_xy() => Along::Arc,
        _ => Along::Band,
    }
}

/// The Z of two straight chords at their XY meeting point (the line-line
/// intersection), or `None` when they are too near parallel for that
/// point to be read.
pub(super) fn meet_depths(
    (a0, a1, za0, za1): (Point2, Point2, f64, f64),
    (b0, b1, zb0, zb1): (Point2, Point2, f64, f64),
) -> Option<(f64, f64)> {
    let (r, s) = ((a1.x - a0.x, a1.y - a0.y), (b1.x - b0.x, b1.y - b0.y));
    let den = r.0 * s.1 - r.1 * s.0;
    let scale = r.0.hypot(r.1) * s.0.hypot(s.1);
    if !(den.is_finite() && scale.is_finite()) || den.abs() <= MEET_SIN_MIN * scale {
        return None;
    }
    let q = (b0.x - a0.x, b0.y - a0.y);
    let t = ((q.0 * s.1 - q.1 * s.0) / den).clamp(0.0, 1.0);
    let u = ((q.0 * r.1 - q.1 * r.0) / den).clamp(0.0, 1.0);
    Some((za0 + t * (za1 - za0), zb0 + u * (zb1 - zb0)))
}
