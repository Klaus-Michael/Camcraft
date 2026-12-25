//! The level end's lead-out arc (#7479 slice B): with
//! `Approach::level_exit_arc` on, a level's last cut leaves along a
//! quarter arc rising tangent to it, in the vertical plane of that cut,
//! instead of the straight lift. It is the arc entry flown backwards:
//! planned by `entry_arc::arc_lead_swept` toward the reversed direction
//! and its fan reversed, so the arc entry's own proof holds it - the
//! whole run lies in this level's cutter-centre area, which is clear of
//! the part at every height over the level (islands only grow
//! downward) and which the level's passes have just cut. The arc's top
//! stays under the plane the lift then rides to. Where no radius fits,
//! the straight lift stays and the level says why.
//!
//! Provenance: the vertical lead-out arc of general CNC practice (public
//! machining handbooks); composed on this codebase's own arc-entry law.
//! No vendor material.

use super::hsm::Seam;
use super::level_ctx::LevelCtx;

use crate::cl::{ArcPlane, Move, MoveKind, PathBuilder};
use crate::entry_arc::arc_lead_swept;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Link;
use crate::machining2d::{chord_clears, ARC_FIT_TOL};

/// The radii tried: the arc radius (the tool diameter when unset), then
/// halved twice.
const TRIES: usize = 3;
/// A rise under this is no lead-out (mm).
const MIN_RISE: f64 = 1e-3;

/// The cut's direction where it ends, in the level plane: a straight
/// move's chord, an XY arc's tangent at its end. `None` for a move that
/// is not a cut on the plane `z`.
fn end_dir(m: &Move, z: f64) -> Option<Point2> {
    let eps = 1e-6;
    if m.kind == MoveKind::Rapid || (m.from.z - z).abs() > eps || (m.to.z - z).abs() > eps {
        return None;
    }
    let d = match m.arc {
        None => Point2::new(m.to.x - m.from.x, m.to.y - m.from.y),
        Some(a) if a.plane == ArcPlane::Xy => {
            let (rx, ry) = (m.to.x - a.center.x, m.to.y - a.center.y);
            if a.ccw { Point2::new(-ry, rx) } else { Point2::new(ry, -rx) }
        }
        Some(_) => return None,
    };
    let l = d.x.hypot(d.y);
    (l.is_finite() && l > eps).then(|| Point2::new(d.x / l, d.y / l))
}

/// Post the lead-out at the end of the level `lvl`, if asked. `ceiling`
/// is the plane the next lift rides to; `seam` names the level's letter.
pub(super) fn close(b: &mut PathBuilder, lvl: &LevelCtx, ceiling: f64, seam: Option<&Seam>) {
    let p = lvl.p;
    let ap = &p.links.approach;
    if !ap.level_exit_arc {
        return;
    }
    let letter = super::developed_entry::letter(seam);
    let say = |b: &mut PathBuilder, why: &str| {
        b.note(format!("level {letter} {:.3}: lead-out: {why} - a straight lift instead", lvl.z));
    };
    if lvl.field.is_some() {
        return say(b, "the arc is not proved onto a lifted shell");
    }
    // A Keep down level link feeds on from here: a rise would be fed
    // straight back down.
    if p.links.level == Link::KeepDown {
        return say(b, "the level link keeps the tool down");
    }
    let Some(d) = b.moves().last().and_then(|m| end_dir(m, lvl.z)) else {
        return say(b, "the level does not end on a cut in its plane");
    };
    let at = b.at();
    let e = Point2::new(at.x, at.y);
    let room = ceiling - lvl.z;
    let mut why = "its run leaves the level's cut area";
    let mut rad = ap.arc_nominal(p.tool_diameter);
    for _ in 0..TRIES {
        let h = rad.min(room);
        if !(h.is_finite() && h > MIN_RISE) {
            why = "there is no room under the clearance";
            break;
        }
        let back = Point2::new(-d.x, -d.y);
        match arc_lead_swept(e, back, lvl.z + h, lvl.z, rad, 0.0, ARC_FIT_TOL, |s, q| chord_clears(lvl.cen, s, q)) {
            Ok(l) => {
                // The fan runs from the top down onto `e`: fly it back up.
                let n = l.fan.len();
                for q in l.fan[..n.saturating_sub(1)].iter().rev() {
                    b.push(MoveKind::Feed, *q, Some(p.feed));
                }
                b.push(MoveKind::Feed, Point3::new(l.start.x, l.start.y, l.top), Some(p.feed));
                return;
            }
            Err(w) => why = w,
        }
        rad *= 0.5;
    }
    say(b, why);
}

#[cfg(test)]
#[path = "level_exit_tests.rs"]
mod tests;
