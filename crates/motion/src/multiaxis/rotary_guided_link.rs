//! The pass links of Rotary Guided (#6464, slice 4 of #6460): how
//! pass `k` hands over to pass `k + 1`.
//!
//! - **One way** (the default, the #6461 program): every pass cuts at
//!   the stated sense, so every pass runs the same way along the axis
//!   and returns the length of the part in air over the hop cylinder.
//! - **Both ways**: every second pass is oriented for the OTHER sense
//!   by the #6288 law. The passes advance `+theta` all the way round,
//!   so the other sense is the other axial direction: the passes
//!   alternate along the axis, and the link is a short Lift at the
//!   part's end. The notes say that the sense alternates.
//! - **Spiral**: both ways, and each end link stays in the cut. It
//!   rides the end ground from the end of pass `k` to the start of
//!   pass `k + 1` (the #5084 seam-ramp idea): a straight blend in
//!   `(axial station, offset)` whose every station is the same
//!   pushed-out ball centre the passes stand on, guarded for contact
//!   at the ball's equator, chorded by the shared walk, read by the
//!   kernel's jump law along its own travel, and then proved by the
//!   swept-ball law the whole-program proof reads
//!   (`rotary_flow_guard::prove_path`: the ball radius plus the
//!   pose's drift between the two ends of each chord). An end the ramp
//!   cannot certify takes the Lift hop, and the notes name the end and
//!   the reason (the Rotary Flow ladder).
//!
//! Air splits inside a pass keep their Lift links in every option.
//!
//! The tangential lead (#6762 part 2): every join a Lift hop makes -
//! the opening, each retract and index-and-plunge, the exit - goes
//! through the shared lead driver (`rotary_lead_drive::Leads`), which
//! writes a proven half circle in place of the plunge or the lift, or
//! keeps them and says why. An end link that stays in the cut takes no
//! lead. Guided's driver also reads the shank column over each lead.
//!
//! Under a radial band (#6466) each walked pass is clipped to the band
//! before it is linked, and an end link that leaves the band anywhere
//! along its chords takes the Lift hop: a link may not cut what the
//! band leaves uncut.
//!
//! Provenance: zigzag (both-ways) rastering with end links, and
//! staying in the cut over a short ramp, from general machining
//! practice; the push-out, the chord walk and the swept-ball law are
//! this codebase's own Rotary Flow parts. No vendor material
//! consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_frame::{cyl_of, station_radial};
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_flow_pass::{PassOut, TOUCH, Walk};
use super::rotary_flow_sense::SenseCtx;
use super::rotary_flow_unwrap::Basis;
use super::rotary_lead::{Body, RotaryLead};
use super::rotary_lead_drive::Leads;
use super::rotary_guided_band::{Band, Tally};
use super::rotary_guided_family::{Family, Field};
use super::rotary_guided_pass::{contact, orient, walk_pass};
use super::rotary_guided_stop::Stop;
use super::rotary_guided_twist::KIND;
use super::rotary_keepout::Keepout;
use super::rotary_ladder::Air;

/// How the passes of one Rotary Guided program follow one another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RotaryGuidedLinks {
    /// Every pass cuts the stated sense, one way along the axis; each
    /// pass is linked to the next over the hop cylinder.
    #[default]
    OneWay,
    /// Every second pass runs the other way along the axis (zigzag),
    /// linked by a short Lift at the part's end. The cut sense
    /// alternates: the stated sense on odd passes, the other on even.
    BothWays,
    /// Both ways, and each end link stays in the cut, riding the end
    /// ground from pass to pass. An end the ramp cannot prove clear
    /// takes the Lift hop, and the notes say so.
    Spiral,
}

impl RotaryGuidedLinks {
    /// The sense pass `k` (1-based) is oriented for.
    fn climb_of(self, climb: bool, k: usize) -> bool {
        if self != Self::OneWay && k.is_multiple_of(2) { !climb } else { climb }
    }

    /// The notes' words for the passes' order and sense.
    pub(super) fn sense_words(self, climb: bool) -> String {
        let word = |c: bool| if c { "climb" } else { "conventional" };
        match self {
            Self::OneWay => format!("every pass cuts {} one way, in order around the part", word(climb)),
            _ => format!(
                "the passes run both ways along the axis, in order around the part: odd passes cut \
                 {}, even passes {} - the axial travel changes sign each pass (#6288)",
                word(climb),
                word(!climb)
            ),
        }
    }
}

/// The pass loop's reads of one program.
pub(super) struct Loop<'a> {
    pub field: &'a Field<'a>,
    pub model: (&'a [Triangle], &'a [[f64; 6]]),
    pub sense: &'a SenseCtx<'a>,
    pub links: RotaryGuidedLinks,
    pub climb: bool,
    /// Ball-centre radius of the pass-link cylinder.
    pub hop: f64,
    /// The tangential lead where a Lift hop joins a pass (#6762), and the
    /// tool body its shank column reads.
    pub lead: (RotaryLead, Body),
    pub tol: f64,
    /// The containment (#6466): each walked pass is clipped to its
    /// radial band before it is linked.
    pub band: &'a Band,
    /// The "Do not touch" trim (#7407), read after the band and the hold.
    pub keep: Option<&'a Keepout>,
    /// A stepdown level (#7471): each kept stretch held outside its
    /// floor and cut on its stock spans only (`rotary_guided_ladder`).
    pub air: Option<&'a Air<'a>>,
}

/// What the loop emitted: the last centre, the counts the notes state,
/// and the lead driver the exit takes.
pub(super) struct Linked<'m> {
    pub last: Option<Point3>,
    pub capped: bool,
    pub lone: usize,
    pub splits: usize,
    pub top: f64,
    pub notes: Vec<String>,
    /// Where passes stop before a steep step (#7176).
    pub stops: Vec<Stop>,
    pub leads: Leads<'m>,
}

/// Walks, orients, clips to the radial band and emits every pass of
/// `fam`, linked as `lp.links` says; `tally` reads what the band met.
pub(super) fn link_passes<'m>(
    lp: &Loop<'m>,
    fam: &Family,
    emit: &mut Emitter<'_>,
    tally: &mut Tally,
) -> Result<Linked<'m>, GenError> {
    let f = lp.field;
    let leads = Leads::new(lp.lead.0, lp.model, lp.hop, lp.tol, KIND).with_column(lp.lead.1);
    let mut out =
        Linked { last: None, capped: false, lone: 0, splits: 0, top: 0.0, notes: Vec::new(), stops: Vec::new(), leads };
    // The pass and offset the last emitted centre belongs to.
    let mut held: Option<(usize, f64)> = None;
    let (mut ramps, mut ends) = (0usize, 0usize);
    for (i, (off, row)) in fam.offs.iter().zip(&fam.rows).enumerate() {
        let k = i + 1;
        let mut walked = walk_pass(f, *off, row, k, lp.tol, lp.model)?;
        orient(lp.sense, &mut walked.runs, lp.links.climb_of(lp.climb, k), k)?;
        (out.capped, out.lone) = (out.capped || walked.capped, out.lone + walked.lone);
        out.stops.append(&mut walked.stops);
        // Air splits are counted before the clip; `j == 0` below is the
        // first KEPT stretch of the pass.
        out.splits += walked.runs.len().saturating_sub(1);
        let kept = lp.band.clip(f, walked.runs, lp.tol, tally);
        // The plan's own reach, read before a stepdown level holds it.
        out.top = kept.iter().flatten().map(|&q| f.rho(q)).fold(out.top, f64::max);
        let kept = match lp.air {
            Some(a) => super::rotary_guided_ladder::held_spans(f.ax, a, kept, lp.tol),
            None => kept,
        };
        let kept = match lp.keep {
            Some(k) => kept.iter().flat_map(|run| k.clip_run(f.ax, run)).collect(),
            None => kept,
        };
        for (j, run) in kept.iter().enumerate() {
            let Some(&first) = run.first() else { continue };
            match out.last {
                None => {
                    out.leads.at_pass(k);
                    out.leads.open(emit, run)?;
                }
                Some(l) => {
                    // Only the first run of a pass meets the pass
                    // before at an end; an air split inside a pass keeps
                    // its Lift link.
                    let end = match held {
                        Some((pk, poff)) if lp.links == RotaryGuidedLinks::Spiral && j == 0 => {
                            ends += 1;
                            Some((pk, end_ramp(lp, (l, poff), (first, *off), k)))
                        }
                        _ => None,
                    };
                    match end {
                        Some((_, Ok(ramp))) => {
                            ramps += 1;
                            out.capped |= ramp.depth_capped;
                            emit.pass(&ramp.centers)?;
                        }
                        Some((pk, Err(why))) => {
                            out.notes.push(format!(
                                "{KIND}: the end link from pass {pk} to pass {k} at axial station {:.3} mm \
                                 cannot stay in the cut ({why}) - it takes the Lift hop",
                                along(f.ax, l)
                            ));
                            hop_to(&mut out.leads, emit, (l, run), k, lp.hop)?;
                        }
                        None => hop_to(&mut out.leads, emit, (l, run), k, lp.hop)?,
                    }
                }
            }
            // A pass the spiral ramp joins is named here.
            out.leads.at_pass(k);
            out.leads.pass(emit, run)?;
            out.last = run.last().copied();
            held = Some((k, *off));
        }
    }
    match lp.links {
        RotaryGuidedLinks::OneWay => {}
        RotaryGuidedLinks::BothWays => out.notes.push(format!(
            "{KIND}: both ways - each pass is linked to the next by a short Lift at the part's end"
        )),
        RotaryGuidedLinks::Spiral => out.notes.push(format!(
            "{KIND}: spiral links - {ramps} of {ends} end links stay in the cut, riding the end ground \
             from pass to pass, each proved by the swept-ball guard"
        )),
    }
    Ok(out)
}

/// The Lift hop from the pass just cut (ending at `l`) onto the stretch
/// `run` of pass `k`: the retract (named by the pass it leaves), then the
/// index and plunge (named pass `k`), each with its lead where proven.
fn hop_to(leads: &mut Leads<'_>, emit: &mut Emitter<'_>, (l, run): (Point3, &[Point3]), k: usize, hop: f64) -> Result<(), GenError> {
    leads.retract(emit, l, hop)?;
    leads.at_pass(k);
    leads.link(emit, l, run, hop)
}

/// The exit off the last pass (ending at `last`): its lead-out, then
/// the feed out along the last radial to the `clear` cylinder; the
/// lead notes. With the lead off, the retract alone and no note.
pub(super) fn exit(mut leads: Leads<'_>, emit: &mut Emitter<'_>, last: Point3, clear: f64) -> Result<Vec<String>, GenError> {
    leads.retract(emit, last, clear)?;
    Ok(leads.notes())
}

/// The station of `q` along the axis.
fn along(ax: &Axis, q: Point3) -> f64 {
    (q - ax.origin).dot(ax.dir)
}

/// A refusal's own words, for a note: the error class and the kind's
/// name taken off.
fn words(e: GenError) -> String {
    let s = e.to_string();
    let s = s.split_once(": ").map_or(s.as_str(), |(_, m)| m).to_string();
    s.strip_prefix(&format!("{KIND}: ")).map_or(s.clone(), str::to_string)
}

/// The in-cut link from the end `a` of one pass (its centre and
/// offset) to the start `b` of the next: the straight blend in
/// `(station, offset)`, every station pushed out and guarded, chorded
/// by the walk, read by the jump law along its travel, held to the
/// radial band (#6466), and every chord proved by the swept-ball law.
/// `Err` holds the reason for the hop.
fn end_ramp(lp: &Loop<'_>, a: (Point3, f64), b: (Point3, f64), k: usize) -> Result<PassOut, String> {
    let f = lp.field;
    let (va, vb) = (along(f.ax, a.0), along(f.ax, b.0));
    let at = |s: f64| -> Result<Point3, GenError> {
        let v = va + (vb - va) * s;
        let c = f.ball(v, f.twist.phi(v) + a.1 + (b.1 - a.1) * s)?.ok_or_else(|| {
            GenError::Invalid(format!("the end ground holds air at axial station {v:.3} mm"))
        })?;
        // The side of the ball and the shank: the swept-ball proof
        // below reads only the ball, so this is the link's one guard
        // against a face at or above the equator (a lug, a shoulder).
        contact(f, c, k).map_err(|_| {
            GenError::Invalid(format!(
                "the link touches the part at or above the ball's equator at axial station {v:.3} mm"
            ))
        })?;
        Ok(c)
    };
    // A uniform seed over the blend; the walk bisects each span to the
    // chord tolerance and the swept-ball law, as it does a pass.
    const SEEDS: usize = 8;
    let what = format!("{KIND}: the end link to pass {k}");
    let walk = Walk { at: &at, facets: lp.model.0, boxes: lp.model.1, r: f.r, tol: lp.tol, what: &what, kind: KIND };
    let mut out = PassOut { centers: vec![a.0], depth_capped: false };
    let mut last = a.0;
    for s in 0..SEEDS {
        let (fa, fb) = (s as f64 / SEEDS as f64, (s + 1) as f64 / SEEDS as f64);
        let pb = if s + 1 == SEEDS { b.0 } else { at(fb).map_err(words)? };
        walk.flatten(fa, last, fb, pb, 0, &mut out).map_err(words)?;
        last = pb;
    }
    refuse_wall(f.ax, f.basis, f.r, &out.centers)?;
    lp.band.holds(f, &out.centers)?;
    if lp.keep.is_some_and(|k| !k.holds(f.ax, &out.centers)) {
        return Err("the link comes within the clearance of a 'Do not touch' item".into());
    }
    prove_link(f.ax, f.basis, lp.model, f.r, &out.centers)?;
    Ok(out)
}

/// The kernel's jump law (#6461) read along the link's own travel: no
/// two centres within half a ball radius of travel across the radial
/// differ in radius by more than the ball radius - such a link would
/// feed up or down a wall, which the radial pose does not prove.
pub(super) fn refuse_wall(ax: &Axis, basis: &Basis, r: f64, cs: &[Point3]) -> Result<(), String> {
    // The travel is read across the radial (the developed length: the
    // axial and the azimuth parts), as the pass law reads axial travel:
    // a climb up the radial is the wall itself, not travel.
    let cy: Vec<(f64, f64, f64)> = cs.iter().map(|&c| {
        let (v, th, rho) = cyl_of(ax, basis, c);
        (v, th, rho.unwrap_or(0.0))
    }).collect();
    let mut s = vec![0.0f64; cs.len()];
    for i in 1..cs.len() {
        let ((v0, t0, r0), (v1, t1, r1)) = (cy[i - 1], cy[i]);
        let dth = (t1 - t0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        let (dv, ds) = (v1 - v0, 0.5 * (r0 + r1) * dth);
        s[i] = s[i - 1] + (dv * dv + ds * ds).sqrt();
    }
    let rho: Vec<f64> = cy.iter().map(|q| q.2).collect();
    for i in 0..cs.len() {
        for j in i + 1..cs.len() {
            if s[j] - s[i] > 0.5 * r {
                break;
            }
            let h = (rho[j] - rho[i]).abs();
            if h > r {
                return Err(format!(
                    "the end ground changes {h:.3} mm in radius within half a ball radius of travel at \
                     axial station {:.3} mm, more than the {:.3} mm ball radius - a wall",
                    along(ax, cs[j]),
                    r
                ));
            }
        }
    }
    Ok(())
}

/// The swept-ball proof of one link's chain of ball centres: every
/// chord keeps the ball radius (less the oracle's float allowance)
/// plus the drift of the radial pose between its two ends off every
/// facet - the law `prove_path` reads over the posted moves.
///
/// A backstop that rarely binds: on ground that is locally convex
/// about the axis the walk's own swept-ball test (`r + tol / 2`)
/// already implies it. It binds on concave ground between stations
/// (a chord that turns the pose more than the walk's midpoint test
/// sees) and on the walk's depth-cap branch, which accepts down to
/// the bare ball with no drift term. There it turns what would be a
/// whole-program refusal by `prove_path` into a hop for this link.
pub(super) fn prove_link(
    ax: &Axis,
    basis: &Basis,
    model: (&[Triangle], &[[f64; 6]]),
    r: f64,
    chain: &[Point3],
) -> Result<(), String> {
    for w in chain.windows(2) {
        let (Some(pa), Some(pb)) = (station_radial(ax, basis, w[0]), station_radial(ax, basis, w[1])) else {
            return Err("a link station stands on the axis line".into());
        };
        let need = r - TOUCH + axis_drift(pa, pb, r);
        let got = seg_clearance(w[0], w[1], model.0, model.1, need + 1e-6);
        if got.is_nan() || got < need {
            return Err(format!(
                "its swept ball comes {:.4} mm from the part, inside the {r:.3} mm ball radius, at \
                 axial station {:.3} mm",
                got.max(0.0),
                along(ax, w[1])
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "rotary_guided_link/rotary_guided_link_tests.rs"]
mod tests;
