//! Implements the entry of the first lap of a 2D Contour level (#8183): the kernel entry stage (a helix or a ramp) onto the start of the lead in of the lap, then proved in the material that the earlier passes cleared (our own design record `docs/decisions/8183-v2-contour-entry.md`; helical and ramp entries as in public machining handbooks, Machinery's Handbook milling entry practice).
//!
//! The entry is how the cutter first meets the level, so it is planned for
//! the first lap only; each later lap of the level starts in material that
//! the finish stage proves cleared. The stage plans in the tool-centre room
//! at the leave; this module then holds each point and each stretch of the
//! entry to the region that the earlier passes swept, and the entry must
//! end at the start of the lead in. A fallback of the stage stays a named
//! fallback of the plan.

use super::{Carry, ContourRecipe, ContourRefusal};
use crate::entry::{Entry, EntryChoice, EntryPlanner, EntryStage, ROOM_TOL};
use crate::finish::FinishLap;
use crate::guide::{Curve, Family};
use crate::plan::Cut;
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, PlanePoint, Point2, Region, region};

/// Refusal reason: a point or a stretch of the entry is outside the region
/// that the earlier passes swept, or the lead in does not start there.
pub const RECIPE_CONTOUR_ENTRY_UNCLEARED: &str = "the entry of the contour leaves the material that the earlier passes cleared";
/// Refusal reason: the entry does not end at the start of the lead in.
pub const RECIPE_CONTOUR_ENTRY_OFF_LEAD: &str = "the entry of the contour does not end at the start of the lead in of its lap";

/// The entry that the operation asks for the first lap of the level: the
/// entry stage (the heights of the level, the arc, the chord tolerance) and
/// the user's choice (a helix or a ramp, its angle and radius).
#[derive(Clone, Copy, Debug)]
pub struct ContourEntry<'a> {
    pub stage: EntryStage,
    pub choice: &'a EntryChoice,
}

fn uncleared(at: Point2) -> Refusal {
    Refusal::new(Stage::Entry, RECIPE_CONTOUR_ENTRY_UNCLEARED)
        .at(at)
        .fix("rough the level wider first, type a smaller helix diameter or a larger ramp angle, or choose the Plunge entry")
}

/// The region that the earlier passes swept, grown by the room tolerance of
/// the entry stage (a stretch on its edge is in it); `at` names the lap.
fn grown(swept: &Region, at: Point2) -> Result<Region, Refusal> {
    swept.offset(ROOM_TOL).map_err(|_| uncleared(at))
}

/// The lead in of `lap`, or the lap itself when it has no lead.
fn lead_of(lap: &FinishLap) -> &[Point2] {
    if lap.lead_in().len() >= 2 { lap.lead_in() } else { lap.lap() }
}

/// The first cut as the entry stage reads it: the lead in of `lap` from its
/// start (the lap itself when it has no lead), as far as it stays in `room`
/// (the swept region: the entry is then proved in it grown by the room
/// tolerance, so a ramp end on its edge is in).
/// The lead in must start there: else the lap has no start in cleared
/// material.
fn first_cut(lap: &FinishLap, room: &Region) -> Result<Cut, Refusal> {
    let path = lead_of(lap);
    let start = *path.first().ok_or_else(|| uncleared(Point2::new(0.0, 0.0)))?;
    if lap.plunge().is_none() || !room.contains(start) {
        return Err(uncleared(start));
    }
    let pieces = room.clip_polyline(path, true).map_err(|_| uncleared(start))?;
    let piece = pieces.into_iter().next().filter(|s| s.first().is_some_and(|q| crate::near(*q, start))).ok_or_else(|| uncleared(start))?;
    let mut pts: Vec<PlanePoint> = Vec::with_capacity(piece.len());
    for q in piece {
        if pts.last().is_none_or(|p: &PlanePoint| !crate::near(p.at(), q)) {
            pts.push(PlanePoint::flat(q)?);
        }
    }
    Cut::new(Curve::new(pts, None, false, 0, Family::Row)?, None)
}

/// Refused unless each point and each stretch of `e` (its last approach
/// point, its descent and its lead) is in `room`, and `e` ends at `start`.
fn prove(e: &Entry, room: &Region, start: Point2) -> Result<(), Refusal> {
    let lead = e.lead().map(|l| l.pts()).unwrap_or_default();
    let path: Vec<Point2> = e.approach().last().into_iter().chain(e.descent()).chain(lead).map(PlanePoint::at).collect();
    if let Some(q) = path.iter().find(|q| !room.contains(**q)) {
        return Err(uncleared(*q));
    }
    if !room.holds_path(&path).map_err(|_| uncleared(start))? {
        return Err(uncleared(start));
    }
    match lead.last().or(e.descent().last()) {
        Some(end) if crate::near(end.at(), start) && end.depth().abs() <= KERNEL_TOL => Ok(()),
        Some(end) => Err(Refusal::new(Stage::Entry, RECIPE_CONTOUR_ENTRY_OFF_LEAD).at(end.at())),
        None => Err(Refusal::new(Stage::Entry, RECIPE_CONTOUR_ENTRY_OFF_LEAD).at(start)),
    }
}

/// The entry of the first lap of `laps`, its verdict carried in `c`; none
/// when the level has no lap.
pub(super) fn plan(c: &mut Carry, rc: &ContourRecipe<'_>, laps: &[FinishLap], e: ContourEntry<'_>) -> Result<Option<Entry>, ContourRefusal> {
    let Some(lap) = laps.first() else { return Ok(None) };
    let what = format!("the {} entry of contour lap 1", e.choice.asked().name());
    let named = |r: Refusal| ContourRefusal::from(r).of(&what);
    let at = lead_of(lap).first().copied().unwrap_or(Point2::new(0.0, 0.0));
    let room = grown(rc.cleared.swept, at).map_err(named)?;
    let cut = first_cut(lap, rc.cleared.swept).map_err(named)?;
    let start = cut.curve().pts().first().map_or(at, PlanePoint::at);
    let centre = region(rc.selection, rc.side, rc.bounds, rc.plane, rc.tool, rc.leave).map_err(named)?;
    let v = e.stage.entry(&cut, &centre, &Region::empty(), e.choice).map_err(named)?;
    let entry = c.take(Stage::Entry, v).map_err(|r| r.of(&what))?;
    prove(&entry, &room, start).map_err(named)?;
    Ok(Some(entry))
}
