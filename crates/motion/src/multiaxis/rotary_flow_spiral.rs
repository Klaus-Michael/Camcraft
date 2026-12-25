//! The Rotary Flow continuous spiral (#5584): ONE curve between the
//! band's two selected edges. In the developed band the spiral is the
//! integral curve that advances the cross fraction one stepover per
//! revolution while theta circulates ONE way: revolution `m` walks the
//! band's place `u` from 0 to 1 at cross `(m + u) / spans`, so
//! consecutive turns stand one stepover apart across the band for the
//! whole wind, and the curve enters on the first edge's guide point
//! and leaves on the second edge, closed by a RING on each edge (#7388:
//! alone, its first and last half turns stand off the guides). There
//! is no lap seam, no link move
//! and no wrap the long way round: where the pair does not close
//! exactly (a picked edge loop the mesher left open by less than the
//! stepover), the curve rides the surface across the gap the short way
//! forward, every crossing station pushed out by the same oracle.
//!
//! The spiral needs a FULL band: both guides wound the same whole
//! number of turns and the pair's seam ends standing within one
//! stepover at the band's own cross fractions. An open pair keeps the
//! lap+link ramp (`rotary_flow_ramp`); the `SpiralLap` style forces
//! that ramp even on a full band.
//!
//! Provenance: constant-lead helical interpolation on developed
//! cylindrical bands (dv/ds = stepover / (2 pi R)) from published
//! 4-axis CAM practice; the chord walk, the push-out and the swept
//! seam law are the pass and ramp modules' own. No vendor material
//! consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_frame::cyl_of;
use super::rotary_flow_pass::{
    PUSH_CAP, PassOut, PushFail, Walk, ball_center, blend_track, station,
};
use super::rotary_flow_unwrap::{Basis, TAU, Unwrapped};

mod rotary_flow_spiral_rings;
pub(super) use rotary_flow_spiral_rings::EdgeRings;
use rotary_flow_spiral_rings::Leg;

/// The whole-turn reading of a track's winding: how many revolutions
/// its unwound azimuth spans, `None` when the span is not a whole
/// number of turns to within a quarter turn (a count it does not
/// state).
fn turns(t: &Unwrapped) -> Option<f64> {
    let (Some(&first), Some(&last)) = (t.th.first(), t.th.last()) else {
        return None;
    };
    let span = last - first;
    let k = (span / TAU).round();
    ((span - k * TAU).abs() <= 0.25 * TAU).then_some(k)
}

/// The developed seam gap: how far the band's place-1 end stands from
/// its place-0 start at cross fraction `t`, in world distance. A full
/// band closes to the corner-lattice dust; a picked edge loop the
/// mesher left open reads the missing arc here.
fn seam_gap(ax: &Axis, b: &Basis, a: &Unwrapped, e: &Unwrapped, t: f64) -> f64 {
    let (th1, v1, r1) = blend_track(a, e, t, 1.0);
    let (th0, v0, r0) = blend_track(a, e, t, 0.0);
    let d = station(ax, b, th1, v1, r1) - station(ax, b, th0, v0, r0);
    d.dot(d).sqrt()
}

/// Is the aligned pair a FULL band the spiral can wind? Both guides
/// must state the SAME winding of exactly ONE turn - the spiral's law
/// advances one stepover per revolution, so a pair that does not
/// encircle the axis (two closed side-wall loops, or open arcs shorter
/// than `step`) or winds more than once states no band the one-rev-per-
/// span read covers - and the seam ends must stand within `step` at
/// the band's own cross fractions - the gap is then development dust
/// under one stepover, the same lattice the chain cleaner collapses,
/// and the blend of the two ends' offsets stays within it at every
/// cross fraction in between.
pub(super) fn band_is_full(ax: &Axis, b: &Basis, a: &Unwrapped, e: &Unwrapped, step: f64) -> bool {
    let (Some(ka), Some(kb)) = (turns(a), turns(e)) else {
        return false;
    };
    ka == kb && ka.abs() == 1.0
        && seam_gap(ax, b, a, e, 0.0) <= step
        && seam_gap(ax, b, a, e, 0.5) <= step
        && seam_gap(ax, b, a, e, 1.0) <= step
}

/// The revolutions the band's spiral walks, `m_start .. m_end`: one
/// revolution per stepover span. EVERY band walks its first
/// revolution, first band or not: the shared boundary chain of a later
/// band is the previous band's cut at that band's one exit point
/// alone - the previous spiral touches the chain nowhere else - so the
/// strip one stepover past the chain is this band's own to sweep. A
/// range that opened at revolution 1 left that strip uncut at each
/// later band's start. A lap band's closing revolution is the entry
/// one (the band closes on itself), so it is dropped - like the pass
/// family's closing pass - but a one-span lap keeps its only
/// revolution. `None` when the range is empty: the band falls back to
/// the pass family.
pub(super) fn spiral_range(lap: bool, spans: usize) -> Option<(usize, usize)> {
    let spans = spans.max(1);
    let (m0, m1) = if lap {
        (0, (spans - 1).max(1))
    } else {
        (0, spans)
    };
    (m0 < m1).then_some((m0, m1))
}

/// The spiral's answer: the chorded ball centers of the whole curve,
/// and whether the walk had to accept a span at the depth cap.
pub(super) struct SpiralOut {
    pub centers: Vec<Point3>,
    pub depth_capped: bool,
}

/// The station oracle of the spiral's walk `leg`, at walk `u`: the
/// blend read at cross `t` (`(m + u) / spans` on the wind, the edge's
/// own 0 or 1 on a closing ring), pushed out along its radial
/// until the oracle clears - the pass module's own read, named for the
/// spiral. The walk reads the band's place `u` itself, or `1 - u` for
/// the `mirror` hand (#6288): the same advance across the band, theta
/// circulating the other way - the spiral of the other cut sense.
#[allow(clippy::too_many_arguments)] // one station's flat read
fn station_at(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    e: &Unwrapped,
    drop: &RadialDrop,
    leg: Leg,
    t: f64,
    u: f64,
    mirror: bool,
    r: f64,
    tol: f64,
) -> Result<Point3, GenError> {
    let (th, v, rho) = blend_track(a, e, t, if mirror { 1.0 - u } else { u });
    let contact = drop.centre_radius(v, th);
    ball_center(ax, basis, facets, boxes, th, v, rho, r, tol, contact).map_err(|why| {
        let msg = match why {
            PushFail::Blocked => format!(
                "Rotary Flow: the spiral at {leg} cross {t:.2} cannot push the ball \
                 clear within {PUSH_CAP} radii - the band is narrower than the tool there"
            ),
            PushFail::Precision => format!(
                "Rotary Flow: the spiral at {leg} cross {t:.2} stands so far from the \
                 axis that a {:.3} mm push-out step is lost in the float spacing",
                0.25 * r
            ),
            PushFail::OutOfReach => PushFail::reach_words(
                &format!("the spiral at {leg} cross {t:.2}"),
                basis.shift,
                rho,
                r,
            ),
        };
        GenError::invalid_at(msg, station(ax, basis, th, v, rho))
    })
}

/// A fresh record for one walk of the spiral: a revolution or a seam
/// crossing. The walk's chord cap reads this record's own stations, so
/// each walk has the budget of one pass (#7272), not the whole wind's.
fn own_budget() -> PassOut {
    PassOut {
        centers: Vec::new(),
        depth_capped: false,
    }
}

/// Append one walk's stations to the band, in the walk's order, and
/// carry its depth-cap flag: a span accepted at the depth cap in any
/// walk is said in the band's notes, never lost in the append.
fn append_walk(out: &mut PassOut, mut part: PassOut) {
    out.depth_capped |= part.depth_capped;
    out.centers.append(&mut part.centers);
}

/// The seam crossing: from walk `leg`'s end station to the next walk's
/// start station when the band does not close exactly. The
/// curve rides the surface across the gap the SHORT way forward - the
/// cylindrical blend of the two stations' own coordinates, chorded by
/// the same walk, every station pushed out by the oracle - so theta
/// stays one-directional and the gap's ground is cut. A crossing the
/// swept-ball law refuses is refused by name (the Lift link is the
/// way back), never posted.
#[allow(clippy::too_many_arguments)] // one crossing's flat read
fn seam_crossing(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    drop: &RadialDrop,
    end: Point3,
    start: Point3,
    leg: Leg,
    r: f64,
    tol: f64,
    out: &mut PassOut,
) -> Result<(), GenError> {
    let refuse = |msg: String, at: Point3| GenError::invalid_at(format!("Rotary Flow: {msg}"), at);
    let (v_e, th_e, rho_e) = cyl_of(ax, basis, end);
    let (v_s, th_s, rho_s) = cyl_of(ax, basis, start);
    let (Some(rho_e), Some(rho_s)) = (rho_e, rho_s) else {
        return Err(refuse(
            "the spiral's seam crossing reads a station on the axis line - no azimuth to cross \
             by"
            .into(),
            start,
        ));
    };
    // The short way forward in theta: the gap's own arc, never the
    // whole revolution backwards (the wrap the lap+link took).
    let mut dth = (th_s - th_e).rem_euclid(TAU);
    if dth > std::f64::consts::PI {
        dth -= TAU;
    }
    let at = |f: f64| -> Result<Point3, GenError> {
        let th = th_e + dth * f;
        let v = v_e + (v_s - v_e) * f;
        let rho = rho_e + (rho_s - rho_e) * f;
        let contact = drop.centre_radius(v, th);
        ball_center(ax, basis, facets, boxes, th, v, rho, r, tol, contact).map_err(|why| {
            let msg = match why {
                PushFail::Blocked => format!(
                    "Rotary Flow: the spiral's seam crossing at {leg} cannot push the \
                     ball clear within {PUSH_CAP} radii - the band is narrower than the tool there"
                ),
                PushFail::Precision => format!(
                    "Rotary Flow: the spiral's seam crossing at {leg} stands so far from \
                     the axis that a {:.3} mm push-out step is lost in the float spacing",
                    0.25 * r
                ),
                PushFail::OutOfReach => PushFail::reach_words(
                    &format!("the spiral's seam crossing at {leg}"),
                    basis.shift,
                    rho,
                    r,
                ),
            };
            GenError::invalid_at(msg, station(ax, basis, th, v, rho))
        })
    };
    // A uniform seed over the crossing's own parameter; the walk
    // bisects each span to the tolerance and the swept-ball law.
    const SEEDS: usize = 8;
    let p0 = at(0.0)?;
    let walk = Walk {
        at: &at,
        facets,
        boxes,
        r,
        tol,
        what: "Rotary Flow: the spiral seam crossing",
        kind: "Rotary Flow",
    };
    // The crossing walks against its own chord budget, as a revolution
    // does (#7272): the cap guards one walk, not the whole wind.
    let mut part = own_budget();
    let mut last = p0;
    let walk = walk.framed(ax, basis);
    for s in 0..SEEDS {
        let fa = s as f64 / SEEDS as f64;
        let fb = (s + 1) as f64 / SEEDS as f64;
        let pb = if s + 1 == SEEDS { at(1.0)? } else { at(fb)? };
        walk.flatten(fa, last, fb, pb, 0, &mut part)?;
        last = pb;
    }
    append_walk(out, part);
    Ok(())
}

/// The continuous spiral over the full band `(a, e)`: revolutions
/// `m_start .. m_end` of the `spans`-division, one chorded curve
/// walked with the pass module's own chord law, closed by the `rings`
/// asked for (a revolution at the wind's entry cross before it, one at
/// its exit cross after it). Each revolution, ring and seam crossing
/// has its own chord budget (#7272). Where the band closes to the
/// corner-lattice dust the walks hand over directly; else the seam
/// crossing rides the surface across. `mirror` winds the other hand:
/// the cut-sense law's choice (#6288).
#[allow(clippy::too_many_arguments)] // one spiral's flat read
pub(super) fn spiral_band(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    e: &Unwrapped,
    drop: &RadialDrop,
    m_start: usize,
    m_end: usize,
    spans: usize,
    cell: f64,
    r: f64,
    tol: f64,
    mirror: bool,
    rings: EdgeRings,
) -> Result<SpiralOut, GenError> {
    let spans = spans.max(1) as f64;
    // The place knots both chains state: the same union flow_pass
    // walks, so every blend kink is a chord endpoint.
    let mut knots: Vec<f64> = a.u.iter().chain(e.u.iter()).copied().collect();
    knots.sort_by(|x, y| x.total_cmp(y));
    knots.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    if knots.len() < 2 {
        return Err(GenError::Empty(
            "Rotary Flow: a guide pair left no arc-length knot to walk".into(),
        ));
    }
    if (*knots.last().unwrap_or(&0.0) - 1.0).abs() > 1e-9 {
        knots.push(1.0);
    }
    if mirror {
        // The walk's own knots: place `x` is walk `1 - x`.
        knots = knots.iter().rev().map(|x| 1.0 - x).collect();
    }
    // The walks in order and their cross: the wind's `(m + u) / spans`,
    // a ring's one fixed cross at the wind's entry or exit.
    let mut walks: Vec<Leg> = Vec::with_capacity(m_end - m_start + 2);
    walks.extend(rings.entry.then_some(Leg::Entry));
    walks.extend((m_start..m_end).map(Leg::Rev));
    walks.extend(rings.exit.then_some(Leg::Exit));
    let cross = |leg: Leg, u: f64| match leg {
        Leg::Rev(m) => (m as f64 + u) / spans,
        Leg::Entry => m_start as f64 / spans,
        Leg::Exit => m_end as f64 / spans,
    };
    let mut out = own_budget();
    // The entry: the first walk's place-0 station - the first edge's
    // own guide point, ring or not.
    let w0 = *walks.first().ok_or_else(|| GenError::Empty("Rotary Flow: the spiral has no revolution".into()))?;
    let first = station_at(ax, basis, facets, boxes, a, e, drop, w0, cross(w0, 0.0), 0.0, mirror, r, tol)?;
    out.centers.push(first);
    let mut last = first;
    for (i, &w) in walks.iter().enumerate() {
        let at = |u: f64| station_at(ax, basis, facets, boxes, a, e, drop, w, cross(w, u), u, mirror, r, tol);
        let walk = Walk {
            at: &at,
            facets,
            boxes,
            r,
            tol,
            what: "Rotary Flow: the spiral",
            kind: "Rotary Flow",
        };
        // Each revolution is the spiral's pass: it walks against the
        // pass's own chord budget (#7272), so the wind states what the
        // pass family states at the same stepover. The stations are
        // appended in the walk's order: a wind under the old one-budget
        // cap is station for station the same.
        let mut rev = own_budget();
        for span in 0..knots.len() - 1 {
            let walk = walk.framed(ax, basis);
            let (u0, u1) = (knots[span], knots[span + 1]);
            let p0 = if span == 0 { last } else { at(u0)? };
            let p1 = at(u1)?;
            walk.flatten(u0, p0, u1, p1, 0, &mut rev)?;
        }
        append_walk(&mut out, rev);
        last = at(1.0)?;
        // The handover: across the seam gap the short way, on the surface.
        if let Some(&n) = walks.get(i + 1) {
            let start = station_at(ax, basis, facets, boxes, a, e, drop, n, cross(n, 0.0), 0.0, mirror, r, tol)?;
            let d = start - last;
            if d.dot(d).sqrt() > 4.0 * cell {
                seam_crossing(ax, basis, facets, boxes, drop, last, start, w, r, tol, &mut out)?;
                last = out.centers.last().copied().ok_or_else(|| {
                    GenError::Invalid("Rotary Flow: the spiral lost its place".into())
                })?;
            } else {
                // The pair closes to the chain cleaner's own dust: the
                // next walk hands over through `last`.
                last = start;
            }
        }
    }
    Ok(SpiralOut {
        centers: out.centers,
        depth_capped: out.depth_capped,
    })
}

#[cfg(test)]
mod rotary_flow_spiral_tests;
#[cfg(test)]
mod rotary_flow_spiral_cap_tests;
#[cfg(test)]
mod rotary_flow_spiral_ring_tests;
