//! #8368: the depth law of a 2D Contour keep-down pass link. A ring-to-ring
//! feed at a level stays down only where the stock above it is at most one
//! stepdown thick: on the path's first level (the drop from the entry top,
//! with any stock carried above Top Z), or where a level above already fed
//! the same way within one stepdown. Elsewhere the level above lifted on
//! that way (or took another one), the stock there stands at full height,
//! and the link lifts and dives at the next ring's lead-in `e2`, whose
//! column the level above opened (`lifted_dive`). Provenance: our own law
//! (the axial engagement of a flat end mill is the stock it meets above its
//! tip); no vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::contour::ContourParams;

/// The keep-down link would feed through stock that no level above cut.
pub(crate) const UNCUT_ABOVE: &str =
    "staying down would have fed through stock that the level above did not cut on that way";

/// Two link ends this near (mm) in XY are the same place.
const SAME: f64 = 1e-6;
/// Slack (mm) on the one-stepdown drop.
const SLACK: f64 = 1e-6;

/// Is the stock over the straight feed from `a` to `e` at `z` at most one
/// stepdown thick? `moves` is the path so far.
pub(super) fn cut_above(p: &ContourParams, moves: &[Move], a: Point2, e: Point2, z: f64) -> bool {
    let step = p.stepdown + SLACK;
    // The path's first level: the carried stock over Top Z plus one stepdown.
    if p.entry_top() - z <= (p.entry_top() - p.top_z).max(0.0) + step {
        return true;
    }
    let near = |q: Point3, r: Point2| (q.x - r.x).hypot(q.y - r.y) <= SAME;
    moves.iter().any(|m| {
        m.kind == MoveKind::Feed
            && m.arc.is_none()
            && (m.from.z - m.to.z).abs() <= SLACK
            && m.from.z > z + SLACK
            && m.from.z - z <= step
            && near(m.from, a)
            && near(m.to, e)
    })
}

/// A keep-down link that `cut_above` lifted: the plain ring dive at `e2`
/// (with the #6254 stand-in note for `asked`), never the asked entry and
/// its substituted dive point, which reads the certified room and not the
/// stock this path left. The dive is posted only where this path has
/// cleared the full tool disc at `e2` down to one stepdown above `z`, or
/// (#8553, a near-net casting) where each part of that disc is so cleared
/// or has none of the setup's stock solid above that height, so the
/// plunge meets at most one stepdown of stock; elsewhere the operation is
/// refused by name. Always `true`: the tool stands on `e2` at `z`.
#[allow(clippy::too_many_arguments)]
pub(super) fn lifted_dive(
    b: &mut PathBuilder,
    p: &ContourParams,
    e2: Point2,
    z: f64,
    hop_z: f64,
    asked: Option<Entry3D>,
    mat_top: Option<f64>,
) -> bool {
    let (above, r) = (z + p.stepdown, p.tool_diameter * 0.5);
    let cast = |s: &super::contour_stock_start::StockSolid| super::contour_dive_open::dive_open(b.moves(), s, e2, above, r);
    if !crate::plunge_law::disc_cleared(b.moves(), e2, above, r) && !p.stock_solid.as_ref().is_some_and(cast) {
        b.note_once(&format!(
            "{} - the ring-to-ring dive at ({:.3}, {:.3}) onto Z {z:.3} has no column the level above opened, \
             and staying down would feed through uncut stock; choose the Retract or Clearance pass link",
            crate::approach::KEEP_DOWN_DIVE_REFUSAL,
            e2.x,
            e2.y
        ));
    }
    super::contour_ring_link::ring_dive(b, p, e2, z, hop_z, asked, mat_top);
    true
}

/// Where a lower level's stand-in axial dive on the bore side lands
/// (`contour_bore`'s `sub`): `d`, the room's choice (`dive_point`), where
/// this path cleared the full tool disc there down to `above`, the level
/// above, so the plunge meets at most that level's stock; else the
/// lead-in's start `e2`, the column every entry one level up took, where
/// that is proved; else `d`, with the operation refused by name. The room
/// is read from the certified region, never from the stock this path left:
/// a dive beside the ring there can stand under the full height. `above`
/// `None` (the path's first engagement): `d`, the stock is one stepdown.
pub(super) fn opened_dive(b: &mut PathBuilder, d: Point2, e2: Point2, z: f64, above: Option<f64>, r: f64) -> Point2 {
    let Some(above) = above else { return d };
    // Cleared: the swept discs prove it, or a move of this path ended on
    // that very axis at or below `above` (an earlier dive there, whose own
    // disc the sweep reading does not count).
    let open = |q: Point2| {
        let stood = |m: &Move| {
            m.kind != MoveKind::Rapid && (m.to.x - q.x).hypot(m.to.y - q.y) <= SAME && m.to.z <= above + SLACK
        };
        b.moves().iter().any(stood) || crate::plunge_law::disc_cleared(b.moves(), q, above, r)
    };
    if open(d) {
        return d;
    }
    if open(e2) {
        return e2;
    }
    b.note_once(&format!(
        "{} - neither the dive at ({:.3}, {:.3}) nor the lead-in's start at ({:.3}, {:.3}) stands in a column \
         the level above cleared, and a plunge there onto Z {z:.3} would meet more than one stepdown of stock",
        crate::approach::CONTOUR_DIVE_REFUSAL,
        d.x,
        d.y,
        e2.x,
        e2.y
    ));
    d
}

#[cfg(test)]
#[path = "contour_pass_depth_tests.rs"]
mod depth_tests;
