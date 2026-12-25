//! #6548: a closed ring steps down in place between levels. A closed ring
//! ends on its own seam, so the retract to the clearance plane and the rapid
//! back over it is a lap of air; where the keep-down law
//! (`contour_link::plan_links`) proves the descent, the ring stays down. The
//! application asks for it with the op's level link `Auto`.
//! Provenance: standard multi-depth contour practice (descend where the cut
//! ends, retract only to cross), our own law; no vendor material.

use super::ContourParams;
use super::arcs::{Seg, push_segs};
use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::links::{DEFAULT_RAMP_ANGLE, Link};

/// The lead-out of a closed ring at level `z`, from the seam `end`. Where
/// the ring stays down for the next level (`stays`), the tool feeds back
/// along the same moves to the seam. Thus each level cuts the stock beside
/// the ring one step down, and the last lead-out is no deeper than the
/// stepdown (#8250).
pub(super) fn push_lead_out(b: &mut PathBuilder, end: Option<Point2>, lead_off: &[Seg], z: f64, feed: f64, stays: bool) {
    push_segs(b, lead_off, z, feed);
    if let (true, Some(end)) = (stays, end) {
        push_segs(b, &reversed(end, lead_off), z, feed);
    }
}

/// `segs`, which start at `start`, walked from their end back to `start`.
fn reversed(start: Point2, segs: &[Seg]) -> Vec<Seg> {
    let mut at = start;
    let mut back = Vec::with_capacity(segs.len());
    for seg in segs {
        match seg {
            Seg::Line(points) => {
                let Some(&last) = points.last() else { continue };
                let mut line: Vec<Point2> = points.iter().rev().skip(1).copied().collect();
                line.push(at);
                back.push(Seg::Line(line));
                at = last;
            }
            Seg::Arc { center, ccw, to } => {
                back.push(Seg::Arc { center: *center, ccw: !ccw, to: at });
                at = *to;
            }
        }
    }
    back.reverse();
    back
}

/// The params with the level link kept down, when the op asks for it
/// (`Approach::stay_down_closed`), states `Clearance`, and no other choice
/// refuses a keep-down link: no standing tab, no overlap past the seam, no
/// control-side compensation (it needs a lead for every engagement), no
/// picked exit point, and one ring only: a keep-down schedule cuts each ring
/// to its floor before the next, and a second ring is cut level by level so
/// that the shank and holder never stand deep beside uncut stock. The
/// flutes must reach below the full material ceiling, and the descent
/// must have a bound that the tool can use.
/// `None` keeps the stated link.
pub(super) fn promote(p: &ContourParams, exit_picked: bool, rings: usize) -> Option<ContourParams> {
    let a = &p.links.approach;
    let applies = a.stay_down_closed
        && p.links.level == Link::Clearance
        && p.tab_count == 0
        && a.overlap <= 0.0
        && !a.compensation.in_control()
        && !exit_picked
        && p.picks.exit.is_empty()
        && rings == 1;
    if !applies {
        return None;
    }

    let stock_top = a.stock_top.unwrap_or(p.top_z);
    let span = p.entry_top().max(stock_top) - p.bottom_z;
    // The keep-down proof covers the cutter, not the shank above its flutes.
    if !stock_top.is_finite()
        || a.material_top.is_some_and(|top| !top.is_finite())
        || !span.is_finite()
        || !a.tool_flute.is_finite()
        || span > a.tool_flute
    {
        return None;
    }

    let arm = p.links.arm(p.entry);
    // The ring helix can use an unbounded single lap, and a wall arc can
    // start with an axial drop. Keep the clearance entry where unproved.
    if arm == Entry3D::Helix || (arm == Entry3D::Arc && !a.center_cutting) {
        return None;
    }

    let mut links = p.links;
    links.level = Link::KeepDown;
    links.validate().ok()?;
    if !a.center_cutting {
        links.ramp_angle = links.ramp_angle.min(DEFAULT_RAMP_ANGLE);
    }
    Some(ContourParams { links, ..p.clone() })
}
