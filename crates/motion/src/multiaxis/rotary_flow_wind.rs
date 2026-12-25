//! The spiral link styles' emission of one Rotary Flow band: the
//! continuous spiral over a full band (#5584, [`emit_wind`]), and the
//! lap spiral of a stepdown level ([`emit_lap_wind`]).
//!
//! Under a radial stepdown a level is the whole finishing curve, held
//! outside the level's floor stations and chords alike
//! ([`Air::hold_wind`]), with no lift inside it: only the air before its
//! first cut and after its last one is left off ([`Air::trim`]), and a
//! curve that cuts nothing is not emitted. The levels join on the
//! clearance cylinder as the Lift ladder's do. What a level rides
//! without cutting is said in its notes.
//!
//! The lap spiral is passes joined by seam ramps (`rotary_flow_ramp`).
//! The ramps are held by the same law, so a run of joined passes is one
//! curve. A seam no ramp can certify takes the Lift hop and is named, as
//! with no stepdown, and starts the next curve.
//!
//! Provenance: [`emit_wind`]'s program with no stepdown moved without a
//! change of behaviour from `rotary_flow.rs` (the 400-line law); the
//! level's hold and trim are our own composition. No vendor material
//! consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_flow_emit::Emitter;
use super::rotary_flow_family::{seam_depth_note, seam_hop_note, Cursor, Family};
use super::rotary_flow_plan::{plan_wind, BandPattern, Passes, PatternMemo};
use super::rotary_flow_ramp::{seam_link, SeamLink};
use super::rotary_flow_sense::orient_spiral;
use super::rotary_flow_spiral::{spiral_band, EdgeRings};
use super::rotary_ladder::Air;
use super::rotary_ladder_wind::Ride;
use super::rotary_lead_drive::Leads;

/// Emits the band's continuous spiral over the revolutions `turns`,
/// closed by `rings`. With `air`, one level of a stepdown: the spiral
/// held outside the level's floor. Answers whether the walk reached the
/// chord depth cap.
#[allow(clippy::too_many_arguments)] // one band's flat state
pub(super) fn emit_wind(
    f: &Family<'_>,
    w: &Passes<'_>,
    turns: (usize, usize),
    rings: EdgeRings,
    emit: &mut Emitter<'_>,
    ld: &mut Leads<'_>,
    cur: &mut Cursor,
    notes: &mut Vec<String>,
    air: Option<&Air<'_>>,
    memo: Option<&PatternMemo>,
) -> Result<bool, GenError> {
    let wind = |mirror| {
        spiral_band(
            f.ax, f.basis, f.facets, f.boxes, f.a, f.b, f.drop, turns.0, turns.1, f.count - 1, f.cell, f.r,
            f.tol_chord, mirror, rings,
        )
    };
    let pat = plan_wind(memo, w, || orient_spiral(w.sense, w.climb, f.k + 1, |o| &o.centers, wind))?;
    let planned = pat.band.first().filter(|c| !c.is_empty()).ok_or_else(|| {
        GenError::Invalid("Rotary Flow: the spiral band held no station".into())
    })?;
    let held;
    let centers: &[Point3] = match air {
        None => planned,
        Some(a) => {
            held = a.hold_wind(planned, f.tol_chord)?;
            let Some((kept, ride)) = a.trim(&held, f.tol_chord) else {
                return Ok(pat.capped); // the whole curve is air on this level
            };
            notes.extend(a.ride_note(&ride));
            notes.extend(a.dive_note(a.dives(planned, f.tol_chord)));
            kept
        }
    };
    enter(f, emit, ld, cur, centers, false)?;
    let n0 = emit.count();
    ld.helix(emit, centers, f.tol_chord)?;
    if let Some(a) = air {
        a.record(centers, n0, emit.count());
    }
    cur.prev_last = centers.last().copied();
    Ok(pat.capped)
}

/// Onto a curve's first station: the program's opening, the clearance
/// cylinder from the band before it, or (`inside` a band) the Lift hop.
fn enter(f: &Family<'_>, emit: &mut Emitter<'_>, ld: &mut Leads<'_>, cur: &mut Cursor, centers: &[Point3], inside: bool) -> Result<(), GenError> {
    if !cur.opened {
        ld.open(emit, centers)?;
        cur.opened = true;
        return Ok(());
    }
    let last = cur.last()?;
    if inside {
        ld.retract(emit, last, f.hop)?;
        return ld.link(emit, last, centers, f.hop);
    }
    // Between bands the hop is the clearance cylinder.
    ld.exit(emit, last)?;
    ld.link(emit, last, centers, f.clearance)
}

/// Emits the passes of `pat` as one stepdown level of the lap spiral:
/// each run of passes joined by seam ramps is one curve, held outside
/// the level's floor and cut from its first pass with stock on it to its
/// last.
pub(super) fn emit_lap_wind(
    f: &Family<'_>,
    pat: &BandPattern,
    emit: &mut Emitter<'_>,
    ld: &mut Leads<'_>,
    cur: &mut Cursor,
    notes: &mut Vec<String>,
    air: &Air<'_>,
) -> Result<(), GenError> {
    let tol = f.tol_chord;
    let seams = pat.seams.get_or_init(|| {
        (1..pat.band.len())
            .map(|e| {
                seam_link(
                    f.ax, f.basis, f.facets, f.boxes, f.a, f.b, f.start + e - 1, f.count,
                    (pat.forward[e - 1], pat.forward[e]), f.cell, f.r, tol, f.drop,
                )
            })
            .collect()
    });
    let passes = pat.band.iter().map(|c| air.hold_wind(c, tol)).collect::<Result<Vec<_>, _>>()?;
    // The held ramp onto pass `e + 1`; `None`: a Lift hop, a new curve.
    let mut ramps: Vec<Option<Vec<Point3>>> = Vec::with_capacity(seams.len());
    for (e, s) in seams.iter().enumerate() {
        ramps.push(match s {
            SeamLink::Ramp { centers, depth_capped } => {
                notes.extend(depth_capped.then(|| seam_depth_note(f, e + 1)));
                Some(air.hold_wind(centers, tol)?)
            }
            SeamLink::Hop { why } => {
                notes.push(seam_hop_note(f, e + 1, why));
                None
            }
        });
    }
    let cuts = |c: &[Point3]| air.cut_range(c, tol).is_some();
    let moves = |c: &[Point3]| c.len().saturating_sub(1);
    let mut ride = Ride::default();
    let mut cut_in_band = false;
    let mut at = 0;
    while at < passes.len() {
        let end = (at..ramps.len()).find(|&e| ramps[e].is_none()).unwrap_or(passes.len() - 1);
        // The curve is passes at..=end. A pass is cut where it, or a ramp
        // on its open side, meets stock.
        let ramp_cuts = |e: usize| ramps[e].as_deref().is_some_and(cuts);
        let first = (at..=end).find(|&e| cuts(&passes[e]) || (e < end && ramp_cuts(e)));
        let last = (at..=end).rev().find(|&e| cuts(&passes[e]) || (e > at && ramp_cuts(e - 1)));
        let (Some(first), Some(last)) = (first, last) else {
            air.skip((at..=end).map(|e| moves(&passes[e])).sum::<usize>());
            air.skip((at..end).filter_map(|e| ramps[e].as_deref().map(moves)).sum::<usize>());
            at = end + 1;
            continue;
        };
        for e in (at..first).chain(last + 1..=end) {
            air.skip(moves(&passes[e]));
            let ramp = if e < first { e } else { e - 1 };
            air.skip(ramps[ramp].as_deref().map_or(0, moves));
        }
        for e in first..=last {
            let whole = &passes[e][..];
            // Only a curve's two ends are trimmed, each inside its own
            // pass; a pass kept for its ramp's cut alone stays whole.
            let (lo, hi) = air.cut_range(whole, tol).unwrap_or((0, moves(whole)));
            let lo = if e == first { lo } else { 0 };
            let hi = if e == last { hi } else { moves(whole) };
            air.skip(moves(whole) - (hi - lo));
            let centers = &whole[lo..=hi];
            if e == first {
                ld.at_pass(e + 1);
                enter(f, emit, ld, cur, centers, cut_in_band)?;
                cut_in_band = true;
            } else if let Some(ramp) = ramps[e - 1].as_deref() {
                let n0 = emit.count();
                emit.ramp(ramp)?;
                air.record(ramp, n0, emit.count());
                ride.add(air.ride(ramp, tol));
            }
            let n0 = emit.count();
            ld.pass(emit, centers)?;
            air.record(centers, n0, emit.count());
            ride.add(air.ride(centers, tol));
            cur.prev_last = centers.last().copied();
        }
        at = end + 1;
    }
    notes.extend(air.ride_note(&ride));
    let dives = pat.band.iter().map(|c| air.dives(c, tol)).sum::<usize>()
        + seams.iter().map(|s| if let SeamLink::Ramp { centers, .. } = s { air.dives(centers, tol) } else { 0 }).sum::<usize>();
    notes.extend(air.dive_note(dives));
    Ok(())
}
