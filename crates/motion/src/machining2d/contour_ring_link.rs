//! The hop and the axial dive that end a contour's ring-to-ring pass link
//! where it does not stay down, and the #6254 naming of that dive as a
//! stand-in entry. Provenance: our own link design over the plunge law
//! (`plunge_law`) and the stand-in dive rule of #5730; general machining
//! practice, no vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Link;

use super::axial_entry::plunge_contour_auto;
use super::contour::ContourParams;
use super::contour_link::guard;

/// Lift from the end of a ring to the hop plane (over clearance for
/// `Link::Clearance`), cross to the lead-in `e2` and dive onto `z`.
///
/// #6254: a dive into stock that the level has not cut stands in for the
/// `asked` entry - named, never silent. `None`: a note already names this
/// dive as the asked entry's stand-in (the wall arc's "grazing dive there
/// instead", the graze that `contour_step::engage_level` posts too).
pub(super) fn ring_dive(
    b: &mut PathBuilder,
    p: &ContourParams,
    e2: Point2,
    z: f64,
    hop_z: f64,
    asked: Option<Entry3D>,
    // #4131: a clipped wall dive's stock cap. `None` is the closed-ring stop.
    mat_top: Option<f64>,
) {
    let cur = b.at();
    let traverse_z = p.carried_hop(hop_z);
    if cur.z < hop_z {
        b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, hop_z), Some(p.feed));
    }
    let clear = p.links.pass == Link::Clearance;
    if clear {
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
        b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, p.clearance_z), None);
    } else if traverse_z > b.at().z {
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, traverse_z), None);
    }
    // #4720 / #6459: a stated feed start or positive Auto plunge height takes
    // the dive directly from clearance to its rapid stop.
    let stated = p.links.approach.feed_start != crate::feed_start::FeedStart::Auto;
    let auto_stop = p.links.approach.plunge_height.is_finite() && p.links.approach.plunge_height > 0.0;
    if !(clear && (stated || auto_stop)) {
        b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, traverse_z), None);
    }
    let solid = p.over_stock(e2) && crate::plunge_law::into_solid(b, e2, z, p.entry_top(), p.tool_diameter * 0.5);
    // The guard runs first, always: the plunge law refuses a tool that is
    // not centre-cutting here.
    if !guard(b, p, e2, z, p.entry_top(), "the ring-to-ring dive at the lead-in")
        && solid
        && let Some(asked) = asked
    {
        super::entry_warn::contour_stand_in_dive(b, asked, e2, z);
    }
    // #4131: a clipped wall dive names its own material top (the stock cap).
    // The scalar entry top sits under a tilted stock, so a rapid to it meets
    // the part. `None` is the closed-ring stop.
    if let Some(mat) = mat_top {
        let a = &p.links.approach;
        super::axial_entry::rapid_to_feed_start(b, e2, z, a.feed_start.rapid_stop(a.plunge_height, mat, hop_z));
        b.push(MoveKind::Plunge, Point3::new(e2.x, e2.y, z), Some(p.plunge_feed));
    } else {
        plunge_contour_auto(b, p, e2, z, hop_z, p.plunge_feed);
    }
}
