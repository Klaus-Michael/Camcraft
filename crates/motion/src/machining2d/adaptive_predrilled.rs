//! Pre-drilled entry for the planar Adaptive plan (#1449, fourth slice).
//! The HSM plan grows from one entry spot, the same on every level, so a
//! proved hole ([`PreHole`], the proof is the caller's - the one the 2-D
//! Pocket reads) is used in one way only: the plan is SEATED on it. The
//! spot is the hole centre and the bore the plan counts on is the tool's
//! own disc, which the proof covers with its clearance - the plan of a
//! plunge entry, moved onto the hole. The ladder's entry law
//! (`predrilled::entry`) then plunges down the hole on every level.
//! The proof covers the tool's disc and no more, so the first turn out
//! of the hole is over the optimal load; the plan says so in its own
//! notes (the tool-size bore, the worst planned load) - never in silence.
//!
//! A hole seats the plan only when
//! - the pass start is Auto (Inside and Outside keep their own start);
//! - its centre stands inside the cutter-centre area, off the wall;
//! - it is proved open to the LAST cut level: a shallower hole would
//!   leave the lower levels with an entry the plan did not count on.
//!
//! Anything else keeps the plan and the entry the operation asked for,
//! said by name, and hands NO hole to the ladder: a plunge down a hole
//! beside a plan that counts on its own bore would feed through solid
//! at a load the plan never read.
//!
//! Provenance: machine-tool handbook practice (an end mill plunged down
//! a start hole drilled oversize, the cut widened from the hole); the
//! seat law is our own design. No vendor material consulted.

use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};

use super::adaptive::boundary_dist;
use super::equal_steps::cut_levels_for;
use super::face::GenError;
use super::pass_start::{PassStart, StartSide};
use super::pocket::{PocketParams, PocketStrategy};
use super::pocket_hsm::{EntryRoom, FeedScales, HELIX_SHARE, Planned, adaptive_ordered_with_feeds, triangle_about};
use super::pocket_hsm_start::adaptive_passes_from_with_feeds;
use super::predrilled::PreHole;

/// The least distance (mm) from the hole centre to the wall of the
/// cutter-centre area: the seat's certified room must hold its triangle.
pub(super) const WALL_ROOM: f64 = 0.05;

/// Height slack: a hole open exactly to the last level's plane serves it.
const Z_EPS: f64 = 1e-6;

/// The entry room on the proved hole that seats the plan, or why none
/// does (the words that follow "pre-drilled entry not used here - ").
pub(super) fn seat(center: &Region, p: &PocketParams, holes: &[PreHole], start: PassStart) -> Result<Result<EntryRoom, String>, GenError> {
    if start != PassStart::Auto {
        return Ok(Err(format!("Pass starts at {} keeps its own start", start.label())));
    }
    let last = cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)?.into_iter().fold(f64::INFINITY, f64::min);
    if !last.is_finite() {
        return Ok(Err("the operation has no cut level".to_owned()));
    }
    let inside: Vec<(&PreHole, f64)> = holes
        .iter()
        .filter(|h| h.usable() && center.contains(h.at))
        .map(|h| (h, boundary_dist(center, h.at)))
        .filter(|(_, clear)| clear.is_finite() && *clear >= WALL_ROOM)
        .collect();
    if inside.is_empty() {
        return Ok(Err("no proved hole stands inside the area the tool centre can reach".to_owned()));
    }
    // The roomiest hole that reaches the last level: the plan grows from it.
    let Some((h, clear)) = inside.iter().filter(|(h, _)| h.floor <= last + Z_EPS).max_by(|a, b| a.1.total_cmp(&b.1)) else {
        let deepest = inside.iter().map(|(h, _)| h.floor).fold(f64::INFINITY, f64::min);
        return Ok(Err(format!(
            "the deepest proved hole in the area is open only to Z {deepest:.3}, above the last level at Z {last:.3}, and an adaptive plan has one entry spot for all its levels"
        )));
    };
    let tess = triangle_about(h.at, 0.01)?;
    Ok(Ok(EntryRoom { seed: h.at, clear: clear - 1e-6, helix_r: 0.0, tess }))
}

/// The Adaptive passes of `pocket_hsm_start::adaptive_passes_from`, seated
/// on a proved hole where one serves (the module law), and the holes the
/// ladder may plunge down: `holes` for a seated plan, none otherwise.
/// With pre-drilled entry off, or no usable hole, the plan is that
/// function's, byte for byte.
pub(super) fn passes_from<'h>(
    region: &Region,
    center: &Region,
    p: &PocketParams,
    what: &str,
    side: &StartSide,
    holes: &'h [PreHole],
    start_pick: Option<Point2>,
) -> Result<(Planned, FeedScales, &'h [PreHole]), GenError> {
    // #3327: a start point seats the entry itself; the plan reads no proved hole.
    if let Some(at) = start_pick {
        let mut planned = super::adaptive_pick::passes_at(center, p, what, side, at)?;
        if p.links.approach.predrilled && holes.iter().any(PreHole::usable) {
            planned.1.insert(0, "entry: pre-drilled entry not used here - a start point keeps its own start; the asked entry stands".to_owned());
        }
        return Ok((planned, Vec::new(), &[]));
    }
    if !(p.links.approach.predrilled && holes.iter().any(PreHole::usable)) {
        let (pl, fs) = adaptive_passes_from_with_feeds(region, center, p, what, side)?;
        return Ok((pl, fs, &[]));
    }
    let why = match seat(center, p, holes, side.start)? {
        Ok(room) => {
            let at = room.seed;
            // No trochoid or ring fallback is taken from the hole: a plan
            // that cannot grow from it gives way to the asked plan below.
            let ((passes, notes, s, room, joins), feed_scales) =
                adaptive_ordered_with_feeds(None, center, p, what, false, None, None, side.start, side.around_part, Some(room), None)?;
            match room {
                Some(r) if s == PocketStrategy::Adaptive && r.seed == at => {
                    // The ladder's own entries elsewhere (a separate
                    // piece, a solid restart) keep the asked helix.
                    let helix_r = if p.entry == Entry3D::Helix {
                        p.helix_radius.min(r.clear - 0.01).min(HELIX_SHARE * r.clear).max(0.0)
                    } else {
                        0.0
                    };
                    return Ok(((passes, notes, s, Some(EntryRoom { helix_r, ..r }), joins), feed_scales, holes));
                }
                _ => "the adaptive plan cannot grow from the proved hole".to_owned(),
            }
        }
        Err(why) => why,
    };
    let ((passes, mut notes, s, room, joins), feed_scales) = adaptive_passes_from_with_feeds(region, center, p, what, side)?;
    notes.insert(0, format!("entry: pre-drilled entry not used here - {why}; the asked entry stands"));
    Ok(((passes, notes, s, room, joins), feed_scales, &[]))
}

#[cfg(test)]
#[path = "adaptive_predrilled_tests.rs"]
mod tests;
