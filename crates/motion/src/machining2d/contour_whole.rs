//! Multi-level whole-model 2D contouring (#2436): when no specific faces or
//! edges are picked, a part whose cross-section grows outward below Top Z (a
//! chamfer, shoulder or open-ended slot floor) cannot stay on the top plane's
//! rings down to Bottom Z. Each depth band walks the active outline as far as
//! the solid allows (`contour_depth::ladder`), then re-slices the part's
//! overhead silhouette (`slice::material_overhead_of`) at the next level down
//! until Bottom Z is reached; unsliceable planes or collapsed lower bands fail
//! closed naming the stopped level. Provenance: 2.5D Z-level outer-profile
//! continuation over textbook polygonal cross-section + downward shadow union;
//! no vendor material consulted.

use std::ops::Range;

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::contour::{PreparedBand, prepare_band};
use super::contour_comp;
use super::contour_depth::{Ladder, PlaneScope, ladder, unread_error};
use super::contour_entry::say;
use super::contour_params::{ContourParams, Side};
use super::contour_start::{self, Picked};
use super::contour_step::Said;
use super::contour_whole_fence::{Planned, Sink, WholePlan, flush};
use super::contour_whole_say::{
    band_limit, continued_bores, forward_band_notes, no_floor_between, no_region_at, note_rings_without_floor,
};
use super::contour_part_gap::say_part_gaps;
use super::contour_whole_gap::say_gap;
use super::contour_whole_reach::{plan_band, reach_up};
use super::contour_whole_slice::{next_region, whole_region_at};
use super::face::GenError;
use super::fillet_tally::FilletTally;

pub(super) const SAME_LEVEL: f64 = 1e-6;

pub(super) fn check_unread(
    lad: &Ladder,
    remaining: &[f64],
    p: &ContourParams,
    b: &PathBuilder,
) -> Result<(), GenError> {
    for (li, why) in lad.unread.iter().enumerate() {
        let Some(why) = why else { continue };
        let k = remaining.iter().position(|z| !lad.walks(li, *z)).unwrap_or(0);
        let z_bad = remaining.get(k).copied().unwrap_or(p.bottom_z);
        let skipped: Vec<String> = remaining[k..].iter().map(|z| format!("{z:.3}")).collect();
        let last = lad.ring(li).last().copied();
        let stopped = last.map_or_else(
            || format!("before first level Z {z_bad:.3}"),
            |z| format!("at Z {z:.3} above Z {z_bad:.3}"),
        );
        let msg = format!(
            "whole-model contour stopped {stopped} (Bottom Z {:.3}) - cannot section deeper ({}): {why}",
            p.bottom_z,
            skipped.join(", ")
        );
        let partial = b.clone().finish();
        return Err(unread_error(msg, why, Some(&partial)));
    }
    Ok(())
}

/// First index in `remaining` that needs a fresh region slice below it: either
/// an outer boundary ring ended before that level, or an interior hole ring
/// ended and a narrower hole opened inside it at that level (counterbore).
pub(super) fn first_split(
    band: &PreparedBand,
    lad: &Ladder,
    remaining: &[f64],
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
    floor_leave: f64,
) -> Result<Option<usize>, GenError> {
    let has_outer = band.loops.iter().any(|l| l.is_ccw());
    let outer_stop = band
        .loops
        .iter()
        .enumerate()
        .filter(|(_, l)| !has_outer || l.is_ccw())
        .filter_map(|(li, _)| remaining.iter().position(|z| !lad.walks(li, *z)))
        .min();
    let limit = outer_stop.unwrap_or(remaining.len());
    let mut hole_stops: Vec<usize> = band
        .loops
        .iter()
        .enumerate()
        .filter(|(_, l)| has_outer && !l.is_ccw())
        .filter_map(|(li, _)| remaining[..limit].iter().position(|z| !lad.walks(li, *z)))
        .collect();
    hole_stops.sort_unstable();
    hole_stops.dedup();
    let mut hole_stop = None;
    for k in hole_stops {
        let z_k = remaining[k];
        let active_holes = band
            .loops
            .iter()
            .enumerate()
            .filter(|(li, l)| !l.is_ccw() && lad.walks(*li, z_k))
            .count();
        let next = whole_region_at(part, bodies, z_k - floor_leave, z_k)?;
        let d = p.tool_diameter * 0.5 + p.stock_to_leave;
        let next_holes = next.offset(d)?.loops().iter().filter(|l| !l.is_ccw()).count();
        if next_holes > active_holes {
            hole_stop = Some(k);
            break;
        }
    }
    Ok(match (outer_stop, hole_stop) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    })
}

pub(super) fn trim_ladder(lad: &Ladder, z_cut: f64) -> Ladder {
    let per_ring: Vec<Vec<f64>> = lad
        .per_ring
        .iter()
        .map(|zs| zs.iter().copied().filter(|&z| z > z_cut + SAME_LEVEL).collect())
        .collect();
    let mut zs: Vec<f64> = per_ring.iter().flatten().copied().collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| a.to_bits() == b.to_bits());
    Ladder { zs, per_ring, unread: lad.unread.clone() }
}

pub(super) fn stopped(msg: String, b: PathBuilder) -> GenError {
    let partial = b.finish();
    if partial.moves.is_empty() {
        GenError::Invalid(msg)
    } else {
        GenError::Invalid(msg).with_ghost(&partial)
    }
}

/// A band's start or exit pick: a miss is kept in `deferred` for a later
/// band to take; a refusal stops the plan (#2539: by type, not by text).
pub(super) fn match_pick(
    res: Result<Option<Picked>, GenError>,
    matched: &mut bool,
    deferred: &mut Option<GenError>,
) -> Result<Option<(usize, Point2)>, GenError> {
    match res? {
        Some(Ok(v)) => {
            *matched = true;
            Ok(Some(v))
        }
        Some(Err(miss)) => {
            *deferred = Some(miss);
            Ok(None)
        }
        None => Ok(None),
    }
}

/// Whole-model `2D Contour` over `part` / `bodies`: starts with `top_region`
/// and continues deeper bands from the part's overhead outline whenever the
/// outer boundary changes below `Top Z`.
pub fn contour_whole_bodies(
    top_region: &Region,
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
) -> Result<Toolpath, GenError> {
    contour_whole_bodies_with(top_region, part, bodies, p, &mut Ok).map(|(path, _)| path)
}

/// [`contour_whole_bodies`] with a caller-supplied per-band region transform
/// (such as boundary controls) and the sequence of regions cut.
pub fn contour_whole_bodies_with(
    top_region: &Region,
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
    area_at: &mut dyn FnMut(Region) -> Result<Region, GenError>,
) -> Result<(Toolpath, Vec<Region>), GenError> {
    if p.side == Side::Inside {
        let path = super::contour::contour_on_bodies(top_region, part, bodies, p)?;
        return Ok((path, vec![top_region.clone()]));
    }
    let mut plan = plan_whole(top_region, part, bodies, p, p.stock_to_leave, area_at)?;
    say_gap(&mut plan.lead_notes, &plan.walked, &plan.planned, p)?;
    say_part_gaps(&mut plan.lead_notes, &plan.walked, p);
    let walked = plan.walked.clone();
    Ok((plan.finish(p)?, walked))
}

/// Plan the depth bands of an Outside whole-model contour, not yet emitted
/// (#4308). The rings stand at `p.stock_to_leave`; the floor reads (slices,
/// depth ladders) take `floor_leave`, so a radial band never moves a floor.
pub(super) fn plan_whole(
    top_region: &Region,
    part: &[Triangle],
    bodies: &[Range<usize>],
    p: &ContourParams,
    floor_leave: f64,
    area_at: &mut dyn FnMut(Region) -> Result<Region, GenError>,
) -> Result<WholePlan, GenError> {
    let _plane_budget = PlaneScope::enter(); // one plane budget for the whole generate (#6534)
    let fp = &ContourParams { stock_to_leave: floor_leave, ..p.clone() };
    fp.validate()?;
    p.validate()?;
    contour_comp::door(p)?;
    if top_region.is_empty() {
        return Err(GenError::Empty("empty footprint".into()));
    }
    let flat = p.ring_levels()?;
    let r = p.tool_diameter * 0.5;
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let mut said = Said::default();
    let mut tally = FilletTally::default();
    let mut lead_notes = Vec::new();
    let mut walked = Vec::new();
    let mut cover = Region::empty();
    let mut remaining: &[f64] = &flat;
    let mut current_region = top_region.clone();
    let mut ceiling = p.top_z;
    let mut used_fallback = false;
    let mut pick_matched = p.picks.first(crate::path_picks::PickRole::Start).is_none();
    let mut exit_matched = p.picks.first(crate::path_picks::PickRole::Exit).is_none();
    let mut deferred_pick = None;
    let mut deferred_exit = None;
    // #2677: bands are planned first and emitted together, so each lead room
    // can fence the other bands' rings on a shared level (contour_whole_fence).
    // An error that carries the partial path flushes them first.
    let mut planned: Vec<Planned> = Vec::new();
    macro_rules! flush_planned {
        () => {
            flush(&mut b, &mut planned, p, &mut Sink { said: &mut said, lead_notes: &mut lead_notes, tally: &mut tally })?
        };
    }

    let mut mid = false;
    let max_bands = flat.len().saturating_mul(2).saturating_add(part.len().saturating_mul(3)).saturating_add(2);
    let mut band_idx = 0usize;
    while !remaining.is_empty() && band_idx <= max_bands {
        let last_z = remaining[remaining.len() - 1];
        let band = prepare_band(&current_region, p)?;
        let refs: Vec<&crate::geo2d::Loop> = band.loops.iter().collect();
        let pick = match_pick(contour_start::pick_ring(&refs, p), &mut pick_matched, &mut deferred_pick)?;
        let exit = match_pick(contour_start::pick_exit(&refs, p), &mut exit_matched, &mut deferred_exit)?;

        let mut ring_notes = Vec::new();
        let lad = ladder(&band.plan, part, bodies, remaining, ceiling, r, floor_leave, &mut ring_notes);
        if check_unread(&lad, remaining, p, &b).is_err() {
            flush_planned!();
            check_unread(&lad, remaining, p, &b)?;
        }
        // #2597: a ring that reaches outside every sweep cut so far starts at Top Z.
        let lad = reach_up(&band, lad, &cover, &flat, part, bodies, fp)?;

        // An intermediate band (the outline changed between the last cut level
        // and the next flat level) cuts only its floor passes above that level.
        let split = if mid { Some(0) } else { first_split(&band, &lad, remaining, part, bodies, p, floor_leave)? };
        match split {
            Some(0) if mid || (band_idx == 0 && !used_fallback) => {
                // A ring can still have floor passes above the next flat level
                // (#2004 floor search): cut them before the re-slice, or that
                // wall is silently left uncut.
                let trimmed = trim_ladder(&lad, remaining[0]);
                let emitted = trimmed.zs.last().is_some_and(|&z| z < ceiling - SAME_LEVEL);
                let mut kept = None;
                if emitted {
                    note_rings_without_floor(&band, &lad, &trimmed, remaining[0], ceiling, &mut lead_notes);
                    walked.push(current_region.clone());
                    ceiling = trimmed.zs.last().copied().unwrap_or(ceiling);
                    kept = Some((band, lad, trimmed, pick, exit));
                } else if mid {
                    say(&mut lead_notes, no_floor_between(remaining[0], ceiling));
                }
                used_fallback = true;
                let (raw, next_mid) = next_region(part, bodies, fp, ceiling, remaining[0], emitted)?;
                mid = next_mid;
                current_region = area_at(raw)?;
                if let Some((band, lad, trimmed, pick, exit)) = kept {
                    let bores = continued_bores(&band, &current_region, r + p.stock_to_leave)?;
                    forward_band_notes(&band, &lad, last_z, Some(bores.as_slice()), ring_notes, &mut lead_notes);
                    plan_band(&mut planned, &mut cover, Planned { band, lad: trimmed, pick, exit }, r)?;
                }
            }
            Some(0) => {
                let msg = format!(
                    "whole-model contour cannot cut Z {:.3} (Bottom Z {:.3}) without gouging ({})",
                    remaining[0],
                    p.bottom_z,
                    ring_notes.join("; ")
                );
                flush_planned!();
                return Err(stopped(msg, b));
            }
            Some(j) => {
                let z_next = remaining[j];
                let trimmed = trim_ladder(&lad, z_next);
                if trimmed.zs.is_empty() {
                    return Err(GenError::Invalid(format!(
                        "whole-model contour produced no cut levels above Z {z_next:.3}"
                    )));
                }
                walked.push(current_region.clone());
                ceiling = trimmed.zs.last().copied().unwrap_or(remaining[j - 1]);
                remaining = &remaining[j..];
                used_fallback = true;
                let (raw, next_mid) = next_region(part, bodies, fp, ceiling, remaining[0], true)?;
                mid = next_mid;
                current_region = match area_at(raw) {
                    Ok(r) => r,
                    Err(e) => {
                        forward_band_notes(&band, &lad, last_z, Some(&[][..]), ring_notes, &mut lead_notes);
                        planned.push(Planned { band, lad: trimmed, pick, exit });
                        flush_planned!();
                        return Err(stopped(no_region_at(ceiling, p.bottom_z, remaining[0], &e), b));
                    }
                };
                let bores = continued_bores(&band, &current_region, r + p.stock_to_leave)?;
                forward_band_notes(&band, &lad, last_z, Some(bores.as_slice()), ring_notes, &mut lead_notes);
                plan_band(&mut planned, &mut cover, Planned { band, lad: trimmed, pick, exit }, r)?;
            }
            None => {
                forward_band_notes(&band, &lad, last_z, None, ring_notes, &mut lead_notes);
                planned.push(Planned { band, lad, pick, exit });
                walked.push(current_region);
                remaining = &[];
                break;
            }
        }
        band_idx += 1;
    }
    if let Some(&z) = remaining.first() {
        flush_planned!();
        return Err(stopped(band_limit(ceiling, p.bottom_z, z), b));
    }
    // The pick refusals come after the emit, as before #4308.
    let pending = deferred_pick.filter(|_| !pick_matched).or(deferred_exit.filter(|_| !exit_matched));
    Ok(WholePlan { b, planned, walked, said, tally, lead_notes, pending })
}
