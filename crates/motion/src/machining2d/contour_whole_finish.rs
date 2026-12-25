//! Radial finish bands of the whole-model 2D contour (#4308): every ring
//! and depth band of the model at one radial allowance, then the next
//! allowance, with the floor allowance held at the operation's stock to
//! leave. Provenance: the band schedule of issue #4204's research, general
//! multi-pass profiling practice and the planar no-crossing rule of tool
//! path verification; our own design.

use std::ops::Range;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Region;
use crate::geometry::Triangle;

use super::contour_finish::{BandKind, ContourFinish, append_band, finish_feed_refusal, finish_schedule, in_band};
use super::contour_params::{ContourParams, Side};
use super::contour_depth::PlaneScope;
use super::contour_whole::plan_whole;
use super::contour_whole_fence::room;
use super::contour_part_gap::say_part_gaps;
use super::contour_whole_gap::say_gap;
use super::face::GenError;

/// The whole-model contour of `contour_whole_bodies_with`, cut once for
/// each radial band of `finish`. Each band is planned fresh at its own
/// radial allowance: its rings, depth bands, re-slices, start and exit
/// picks and leads. The slices and depth ladders read the floor allowance
/// `p.stock_to_leave` in every band. All bands are planned before any is
/// emitted, so each lead room is fenced against the rings of every other
/// band on a shared level. The rough band cuts at `p.feed`, the finishing
/// and spring bands at `finish_feed` (or `p.feed`). Between bands the tool
/// rises to the clearance plane. A band that cannot be planned or emitted,
/// or that cuts nothing, refuses the operation by its name. Returns the
/// path and the regions the rough band walked.
pub fn contour_finish_whole(
    top_region: &Region,
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
    finish: &ContourFinish,
    finish_feed: Option<f64>,
    area_at: &mut dyn FnMut(Region) -> Result<Region, GenError>,
) -> Result<(Toolpath, Vec<Region>), GenError> {
    let _plane_budget = PlaneScope::enter(); // the radial bands share one plane budget (#6534)
    p.validate()?;
    if p.side == Side::Inside {
        return Err(GenError::Invalid(
            "the finish sequence of a whole-model contour cuts from the Outside side - switch Side to Auto or Outside"
                .into(),
        ));
    }
    if let Some(why) = finish_feed_refusal(finish_feed) {
        return Err(GenError::Invalid(why));
    }
    let bands = finish_schedule(p.stock_to_leave, finish)?;
    if let Some(why) = finish.work_refusal(p.ring_levels()?.len()) {
        return Err(GenError::Invalid(why));
    }
    let count = bands.len();
    let mut plans = Vec::with_capacity(count);
    let mut params = Vec::with_capacity(count);
    for (k, band) in bands.iter().enumerate() {
        let mut bp = p.clone();
        bp.stock_to_leave = band.leave;
        if band.kind != BandKind::Rough {
            bp.feed = finish_feed.unwrap_or(p.feed);
        }
        let plan = plan_whole(top_region, part, bodies, &bp, p.stock_to_leave, area_at)
            .map_err(|e| in_band(e, k + 1, count, band))?;
        plans.push(plan);
        params.push(bp);
    }
    // One fence over the depth bands of every radial band (#2677 across #4303's bands).
    let mut all = Vec::new();
    let mut sizes = Vec::with_capacity(count);
    for plan in &mut plans {
        sizes.push(plan.planned.len());
        all.append(&mut plan.planned);
    }
    // The stock that stays is outside the sweeps of every radial band (#2672).
    if let Some(first) = plans.first_mut() {
        say_gap(&mut first.lead_notes, &first.walked, &all, p)?;
        say_part_gaps(&mut first.lead_notes, &first.walked, p);
    }
    let rooms = (0..all.len()).map(|i| room(&all, i, false)).collect::<Result<Vec<_>, _>>()?;
    let mut fenced = all.into_iter().zip(rooms);
    let mut path = Toolpath::new(Vec::new());
    let mut walked = None;
    for (k, ((mut plan, bp), size)) in plans.into_iter().zip(&params).zip(sizes).enumerate() {
        let band = &bands[k];
        let (planned, rooms): (Vec<_>, Vec<_>) = fenced.by_ref().take(size).unzip();
        plan.planned = planned;
        let regions = std::mem::take(&mut plan.walked);
        let next = plan.emit_with(rooms, bp).map_err(|e| in_band(e, k + 1, count, band).after_moves(&path.moves))?;
        if !next.moves.iter().any(|m| m.kind == MoveKind::Feed) {
            let why = GenError::Invalid("the band has no cutting move".into());
            return Err(in_band(why, k + 1, count, band));
        }
        append_band(&mut path, next, p.clearance_z);
        walked.get_or_insert(regions);
    }
    Ok((path, walked.unwrap_or_default()))
}
