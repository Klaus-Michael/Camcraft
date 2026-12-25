//! The links of the V2 2D Contour between laps and between levels (#7781):
//! the clearance and the retract plane, which `ContourParams::validate`
//! holds at or above the top, and the keep-down link, which stays at depth
//! only on a line whose whole tool disc stays in material that the earlier
//! passes and the laps before it cleared, within the maximum stay-down
//! length; else it lifts to the retract plane with a named note. Provenance:
//! our own design record `docs/decisions/7781-v2-contour-links.md`; the
//! dilation-erosion of polygon geometry (Minkowski operations, de Berg et
//! al., Computational Geometry, ch. 13).

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::links::{Link, NOT_PROVED, TOO_LONG};

use super::super::contour_params::ContourParams;

/// The longest piece of a keep-down line outside the cleared area (mm).
const OUTSIDE: f64 = 1e-3;

/// Cutter-centre paths, one polyline for each cut.
pub(super) type Cuts = Vec<Vec<Point2>>;

/// Where a lap ended, and the cutter-centre paths that cleared its level:
/// the earlier passes and the laps of the level so far.
pub(super) struct End {
    pub at: Point3,
    pub cleared: Cuts,
}

/// The link of kind `kind` from `end` to the plunge point `to` of the next
/// lap at depth `z`.
pub(super) fn link(b: &mut PathBuilder, cp: &ContourParams, kind: Link, end: &End, to: Point2, z: f64) {
    let a = end.at;
    if kind == Link::KeepDown {
        match stay(cp, end, to, z) {
            Ok(()) => {
                b.push(MoveKind::Feed, Point3::new(to.x, to.y, a.z), Some(cp.feed));
                if z < a.z {
                    b.push(MoveKind::Plunge, Point3::new(to.x, to.y, z), Some(cp.plunge_feed));
                }
                return;
            }
            Err(why) => b.note(format!(
                "V2 contour: the keep-down link from ({:.3}, {:.3}) at Z{:.3} lifts to the retract plane: it is {why}",
                a.x, a.y, a.z
            )),
        }
    }
    let up = if matches!(kind, Link::Retract | Link::KeepDown) { cp.retract_z } else { cp.clearance_z };
    b.push(MoveKind::Rapid, Point3::new(a.x, a.y, up), None);
    b.push(MoveKind::Rapid, Point3::new(to.x, to.y, up), None);
    if up > cp.retract_z {
        b.push(MoveKind::Rapid, Point3::new(to.x, to.y, cp.retract_z), None);
    }
    b.push(MoveKind::Plunge, Point3::new(to.x, to.y, z), Some(cp.plunge_feed));
}

/// The proof of a keep-down line from `end` to `to` at the depth of `end`:
/// within the maximum stay-down length, not rising, and each point of it
/// the centre of a tool disc inside the cleared area of that level.
fn stay(cp: &ContourParams, end: &End, to: Point2, z: f64) -> Result<(), &'static str> {
    let a = Point2::new(end.at.x, end.at.y);
    if !cp.links.within_stay_down((to.x - a.x).hypot(to.y - a.y)) {
        return Err(TOO_LONG);
    }
    if z > end.at.z {
        return Err(NOT_PROVED);
    }
    let r = cp.tool_diameter * 0.5;
    let cleared = Region::sweep(&end.cleared, r).and_then(|u| u.offset(-r)).map_err(|_| NOT_PROVED)?;
    let out = cleared.clip_polyline(&[a, to], false).map_err(|_| NOT_PROVED)?;
    let outside: f64 = out.iter().flat_map(|s| s.windows(2)).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    if outside <= OUTSIDE { Ok(()) } else { Err(NOT_PROVED) }
}
