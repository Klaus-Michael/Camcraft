//! #8795: may a contour feed straight from `a` to `e` at the level it just
//! cut? Only where the stock over that way is at most one stepdown thick.
//! The lead chord of a stay-down arc runs behind the seam. Where it leaves
//! the ring that the levels above cut (an inside corner that Blend turns
//! rounded), the stock there stands up to Top Z. Provenance: our own law
//! (the axial engagement of a flat end mill is the stock it meets above its
//! tip; the swept discs of the earlier cuts); no vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;

use super::contour::ContourParams;
use super::lead_fit::slack;
use super::ring::dist;

/// Why a stay-down arc does not fit: its chord meets uncut stock.
pub(super) const CHORD_UNCUT: &str = "the levels above left more than one stepdown of stock on the arc's lead chord";

/// Slack (mm) on heights and on the ends of a covered piece.
const EPS: f64 = 1e-6;
/// Chord tolerance (mm) of an arc read as straight pieces.
const CHORD_TOL: f64 = 0.01;
/// Pitch of the disc proofs along an uncovered piece, as a fraction of the
/// tool radius. Between two open discs this near, the tool sweeps a sliver
/// less than `r * PITCH^2 / 8` wide: under 0.001 mm for each radius to 3 mm.
const PITCH: f64 = 0.05;
/// More disc proofs than this on one way: not proved.
const MAX_DISCS: f64 = 4096.0;

/// Is the stock over the straight feed from `a` to `e` at `z` at most one
/// stepdown thick? True on the path's first level (with the stock carried
/// over Top Z, as `contour_pass_floor::cut_above`). Below it, each point of
/// the way lies on the centre line of an earlier cut at most one stepdown
/// above `z`, within the lead room's slack, or its full tool disc is proved
/// open down to there. A sufficient proof: a miss costs a shorter arc or
/// the named plunge at the seam.
pub(super) fn way_cut(p: &ContourParams, moves: &[Move], a: Point2, e: Point2, z: f64) -> bool {
    let len = dist(a, e);
    if !(len.is_finite() && z.is_finite()) {
        return false;
    }
    if p.entry_top() - z <= (p.entry_top() - p.top_z).max(0.0) + p.stepdown + EPS {
        return true;
    }
    let (above, r) = (z + p.stepdown, p.tool_diameter * 0.5);
    let open = |q: Point2| {
        !p.over_stock(q)
            || crate::plunge_law::disc_cleared(moves, q, above, r)
            || p.stock_solid.as_ref().is_some_and(|s| super::contour_dive_open::dive_open(moves, s, q, above, r))
    };
    if len <= EPS {
        return open(a);
    }
    let at = |s: f64| Point2::new(a.x + (e.x - a.x) * s / len, a.y + (e.y - a.y) * s / len);
    uncovered(moves, a, e, len, above, slack(p)).into_iter().all(|(s0, s1)| {
        let n = ((s1 - s0) / (PITCH * r)).ceil().max(1.0);
        if n.is_nan() || n > MAX_DISCS {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 1 <= n <= MAX_DISCS
        let k = n as usize;
        (0..=k).all(|i| open(at(s0 + (s1 - s0) * i as f64 / k as f64)))
    })
}

/// The pieces of the way `a`-`e` (by their distance from `a`) that lie on no
/// centre line, within `tol`, of a cut wholly at or below `above`.
fn uncovered(moves: &[Move], a: Point2, e: Point2, len: f64, above: f64, tol: f64) -> Vec<(f64, f64)> {
    let (ux, uy) = ((e.x - a.x) / len, (e.y - a.y) / len);
    let mut on: Vec<(f64, f64)> = moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) <= above + EPS)
        .flat_map(|m| m.segments3(CHORD_TOL))
        .filter(|(f, t)| f.z.max(t.z) <= above + EPS)
        .filter_map(|(f, t)| {
            // Along and off the way, at both ends of the piece.
            let along = |x: f64, y: f64| (x - a.x) * ux + (y - a.y) * uy;
            let off = |x: f64, y: f64| (y - a.y) * ux - (x - a.x) * uy;
            let (s0, s1) = (along(f.x, f.y), along(t.x, t.y));
            let (d0, d1) = (off(f.x, f.y), off(t.x, t.y));
            // The part of the piece that lies within `tol` of the way's line.
            let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
            if (d1 - d0).abs() > f64::EPSILON {
                let (u, v) = ((-tol - d0) / (d1 - d0), (tol - d0) / (d1 - d0));
                (lo, hi) = (lo.max(u.min(v)), hi.min(u.max(v)));
            } else if d0.abs() > tol {
                return None;
            }
            let (q0, q1) = (s0 + (s1 - s0) * lo, s0 + (s1 - s0) * hi);
            (lo <= hi).then_some((q0.min(q1), q0.max(q1)))
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut gaps, mut reached) = (Vec::new(), 0.0);
    for (s0, s1) in on {
        if s0 > reached + EPS && reached < len - EPS {
            gaps.push((reached, s0.min(len)));
        }
        reached = s1.max(reached);
    }
    if reached < len - EPS {
        gaps.push((reached, len));
    }
    gaps
}

#[cfg(test)]
#[path = "contour_way_cut_tests.rs"]
mod tests;
