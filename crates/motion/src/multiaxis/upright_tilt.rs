//! The upright-first pose law (the 3D finish's holder tilt): the ball
//! path a 3-axis finish planned keeps the setup's own tool axis, and the
//! spindle leans only where its holder would touch the part - by the
//! least angle that clears, eased along the cut so the rotaries turn
//! smoothly. Law (f) makes the lean free: a sphere's envelope is the
//! same about its own centre whatever the axis, so every lean turns the
//! tool about the ball's centre ([`super::retip`]) and the cut the plan
//! made is the cut the posed path makes. What a lean does change is
//! everything ABOVE the ball, so the flute's band above the equator is
//! judged with the shank and holder: a lean never swings the flute into
//! a wall the ball is touching.
//!
//! The law, run by run (the cutting moves between two hops):
//! 1. stations every [`STEP`] mm along the cut, arcs at their chords;
//! 2. at each station the least lean that clears over [`SPOKES`]
//!    bearings - upright wherever upright clears;
//! 3. one bearing per station: the clear bearings within [`EASE`] mm
//!    either side, averaged by the lean each needs;
//! 4. on that bearing the least lean that clears (the station's own
//!    best bearing where that one has none), raised so the lean changes
//!    at most [`LEAN_RATE`] degrees per mm along the run, and confirmed
//!    clear;
//! 5. a station no lean inside the cap clears refuses the path by name,
//!    and so does a station whose complete axis (lean and bearing) must
//!    turn more than [`RATE`] degrees per mm to reach its pose.
//!
//! A run's first station is judged at the run's start point too, in the
//! pose it starts in. The poses post through the stamp's own laws
//! ([`super::stamp_emit`]): the lean is modal, a move that never leans
//! keeps its exact intent, and a pose that arrives from air swings at a
//! standstill - about the ball's centre, every pose of the turn judged,
//! a swing that touches refusing the path ([`Swing::AboutBall`]). The holder is judged
//! [`CLEAR`] mm fat; the flute, and a shank no wider than the ball and
//! the plan's tolerance, ride the plan's own cut, so they are judged
//! that tolerance inside the ball's radius ([`judged`]). The law reads
//! the part, as the 5-axis kinds' dodge does: the stock and the
//! fixtures are the verifier's.
//!
//! Provenance: leaning the tool axis about a fixed ball centre to keep
//! the holder off the part is published 5-axis practice; the search and
//! the easing are this codebase's own. No vendor material consulted.

use std::ops::Range;

use crate::cl::{is_vertical, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{GenError, ARC_FIT_TOL};

use super::avoid::{flute_hits_at, shank_hits_at, Shank};
use super::retip::{along, UP};
use super::stamp::{Station, ESCAPE_CAP};
use super::stamp_emit::Swing;

#[path = "upright_search.rs"]
mod search;
#[path = "upright_reach.rs"]
mod reach;
pub use reach::upright_touch;
use search::{ease, fill_gaps, least_on, least_over_spokes, too_fast, Refusal};

/// Longest station spacing along a cut, mm.
const STEP: f64 = 1.0;
/// Fastest turn of the complete tool axis along a cut, degrees per mm of
/// ball travel.
const RATE: f64 = 2.0;
/// Fastest change of the lean alone that the easing makes, degrees per
/// mm: below [`RATE`], so a bearing that drifts on an eased stretch has
/// room inside the axis's own rate.
const LEAN_RATE: f64 = 1.5;
/// How far either side a station's bearing reads its neighbours', mm.
const EASE: f64 = 5.0;
/// The clearance kept round the holder, mm.
const CLEAR: f64 = 1.0;
/// Bearings the least-lean search tries.
const SPOKES: usize = 24;
/// The search's coarse step and its resolution, degrees.
const COARSE: f64 = 2.0;
const RES: f64 = 0.25;
/// How far below the record the reach judge sets the bands, mm: a band
/// that only meets the material reads as touching it.
const TOUCH: f64 = 1e-6;

/// The one domain of a holder tilt's widest lean, by name: absent (off),
/// or finite, more than 0 and at most the escape cap. The commands and
/// the project load ask it at the door; [`upright_tilt`] repeats it.
#[must_use]
pub fn holder_tilt_refusal(max_tilt_deg: Option<f64>) -> Option<String> {
    max_tilt_deg.filter(|&a| !(a.is_finite() && a > 0.0 && a <= ESCAPE_CAP)).map(|a| {
        format!("the holder tilt leans more than 0 and at most {ESCAPE_CAP:.0} degrees, got {a}")
    })
}

/// Lean the upright ball path `path` (tips, a 3-axis finish's) only
/// where the holder needs it. `r` is the ball radius, `shank` the tool
/// above the ball, `max_tilt_deg` the widest lean from the setup's axis,
/// `inset` how far inside the ball's envelope the flute may sit before
/// it reads as cutting (the plan's tolerance). A path that never needs
/// a lean comes back as it went in.
pub fn upright_tilt(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    shank: &Shank,
    max_tilt_deg: f64,
    inset: f64,
) -> Result<Toolpath, GenError> {
    if !path.cycles.is_empty() {
        return Err(GenError::Invalid("a holder tilt cannot re-pose drill cycles".into()));
    }
    if !(r.is_finite() && r > 0.0) {
        return Err(GenError::Invalid(format!(
            "a holder tilt needs a finite positive ball radius, got {r}"
        )));
    }
    if let Some(why) = holder_tilt_refusal(Some(max_tilt_deg)) {
        return Err(GenError::Invalid(why));
    }
    let inset = if inset.is_finite() { inset.max(0.0) } else { 0.0 };
    let boxes = boxes_of(facets);
    let fat = judged(shank, r, inset);
    let clear = |c: Point3, a: [f64; 3]| {
        !shank_hits_at(c, a, r, &fat, facets, &boxes)
            && !flute_hits_at(c, a, r, shank.flute_len, inset, facets, &boxes)
    };
    let st = stations(path, r);
    let mut theta = vec![0.0f64; st.len()];
    let mut bearing = vec![f64::NAN; st.len()];
    for run in runs_of(&st) {
        pose_run(&st[run.clone()], &clear, max_tilt_deg, &mut theta[run.clone()], &mut bearing[run.clone()]).map_err(
            |why| {
                let k = match why {
                    Refusal::Touch(k) | Refusal::Rate(k) => k,
                };
                let (mv, c) = (st[run.start + k].mv, st[run.start + k].to);
                let at = format!("at move {mv} (its tip at X{:.3} Y{:.3} Z{:.3} in the setup)", c.x, c.y, c.z - r);
                GenError::Invalid(match why {
                    Refusal::Touch(_) => format!(
                        "the holder touches the part {at} even leaning {max_tilt_deg:.0} deg from the setup's axis - \
                         widen the holder tilt, use a longer tool, or turn the holder tilt off"
                    ),
                    Refusal::Rate(_) => format!(
                        "the holder tilt must turn the tool axis faster than {RATE:.0} deg per mm {at} to clear the \
                         part - use a longer tool, or turn the holder tilt off"
                    ),
                })
                .with_ghost_moves(path.moves.get(..mv).unwrap_or_default())
            },
        )?;
    }
    // The stamp's modal law: once a lean is stated every station states
    // its pose, and a rapid travels under the pose it inherits.
    let mut poses: Vec<Option<[f64; 3]>> = Vec::with_capacity(st.len());
    let (mut held, mut leaned, mut leans) = (UP, false, 0usize);
    let mut widest = 0.0f64;
    for (k, s) in st.iter().enumerate() {
        let lean = (s.kind != MoveKind::Rapid && theta[k] > 0.0).then(|| pose_of(theta[k], bearing[k]));
        if lean.is_some_and(|a| !is_vertical(&a)) {
            leaned = true;
            leans += 1;
            widest = widest.max(theta[k]);
        }
        let pose = match (s.kind, leaned) {
            (_, false) => lean,
            (MoveKind::Rapid, true) => Some(held),
            (_, true) => lean.or(Some(UP)),
        };
        held = pose.unwrap_or(UP);
        poses.push(pose);
    }
    if !leaned {
        return Ok(path.clone());
    }
    for p in poses.iter_mut().filter(|p| p.is_none()) {
        *p = Some(UP);
    }
    let kinds: Vec<MoveKind> = st.iter().map(|s| s.kind).collect();
    let swing = Swing::AboutBall(&clear);
    let mut out = super::stamp_emit::emit(path, &st, &poses, &kinds, &vec![None; st.len()], r, &swing)?;
    path.copy_notes_to(&mut out);
    out.notes.push(format!(
        "the holder tilt leans the tool up to {widest:.1} deg at {leans} of {} stations so the holder clears the part",
        st.len()
    ));
    Ok(out)
}

/// The tool above the ball as the law judges it: the holder [`CLEAR`]
/// mm fat; a shank no wider than the ball's radius and `inset` rides the
/// plan's own cut beside the flute, so it is judged `inset` inside the
/// ball's radius, as the flute is - else every wall the ball rides would
/// read as touched by a shank a few microns over the ball. That band
/// never falls under half the ball's radius (#5634 review): a tolerance
/// as wide as a small tool must not erase its shank.
fn judged(shank: &Shank, r: f64, inset: f64) -> Shank {
    let shank_r = if shank.shank_r <= r + inset + 1e-9 { (r - inset).max(0.5 * r) } else { shank.shank_r };
    Shank { shank_r, holder_r: shank.holder_r + CLEAR, ..*shank }
}

/// The unit axis leaning `theta` degrees from upright toward `bearing`
/// (radians, counterclockwise from +X in the setup's XY).
fn pose_of(theta: f64, bearing: f64) -> [f64; 3] {
    let (s, c) = theta.to_radians().sin_cos();
    [s * bearing.cos(), s * bearing.sin(), c]
}

fn boxes_of(facets: &[Triangle]) -> Vec<[f64; 6]> {
    facets
        .iter()
        .map(|f| {
            [
                f.a.x.min(f.b.x.min(f.c.x)),
                f.a.y.min(f.b.y.min(f.c.y)),
                f.a.z.min(f.b.z.min(f.c.z)),
                f.a.x.max(f.b.x.max(f.c.x)),
                f.a.y.max(f.b.y.max(f.c.y)),
                f.a.z.max(f.b.z.max(f.c.z)),
            ]
        })
        .collect()
}

/// The plan's balls: every tip lifted `r` up the setup's axis, arcs at
/// their chords, cutting pieces cut to at most [`STEP`] mm (a rapid is
/// one station: it holds a pose, it never chooses one).
fn stations(path: &Toolpath, r: f64) -> Vec<Station> {
    stations_by(path, r, &|_| STEP, usize::MAX).unwrap_or_default()
}

/// [`stations`] with the longest spacing of a cutting piece given by
/// `step` (from the piece's tip-to-tip vector), or `None` once more than
/// `cap` stations would be made.
fn stations_by(path: &Toolpath, r: f64, step: &dyn Fn([f64; 3]) -> f64, cap: usize) -> Option<Vec<Station>> {
    let mut st = Vec::with_capacity(path.moves.len());
    for (i, mv) in path.moves.iter().enumerate() {
        let mut ends: Vec<Point3> = match mv.arc {
            Some(_) => mv.segments3(ARC_FIT_TOL).into_iter().map(|(_, e)| e).collect(),
            None => Vec::new(),
        };
        if ends.is_empty() {
            ends.push(mv.to);
        }
        let (mut tip, mut from) = (mv.from, along(mv.from, UP, r));
        for e in ends {
            let d = [e.x - tip.x, e.y - tip.y, e.z - tip.z];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let pieces = (len / step(d).min(STEP)).ceil();
            let n = if mv.kind == MoveKind::Rapid || !len.is_finite() {
                1
            } else if !(pieces.is_finite() && pieces < (cap - st.len().min(cap)) as f64) {
                return None;
            } else {
                (pieces as usize).max(1)
            };
            if st.len() + n > cap {
                return None;
            }
            for k in 1..=n {
                let q = if k == n { e } else { along(tip, d, k as f64 / n as f64) };
                let to = along(q, UP, r);
                st.push(Station { kind: mv.kind, feed: mv.feed, from, to, mv: i });
                from = to;
            }
            tip = e;
        }
    }
    Some(st)
}

/// The runs: each stretch of consecutive cutting stations.
fn runs_of(st: &[Station]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < st.len() {
        if st[k].kind == MoveKind::Rapid {
            k += 1;
            continue;
        }
        let start = k;
        while k < st.len() && st[k].kind != MoveKind::Rapid {
            k += 1;
        }
        out.push(start..k);
    }
    out
}

/// One run's leans: `theta` (degrees from upright, 0 = upright) and
/// `bearing` (radians) per station. A station is judged at its end; the
/// run's first station also at the run's start point, which it starts
/// in its own pose. `Err` names the station of the run that refuses.
fn pose_run(
    st: &[Station],
    clear: &impl Fn(Point3, [f64; 3]) -> bool,
    cap: f64,
    theta: &mut [f64],
    bearing: &mut [f64],
) -> Result<(), Refusal> {
    let n = st.len();
    let mut s = vec![0.0f64; n];
    for k in 1..n {
        let d = st[k].to - st[k - 1].to;
        s[k] = s[k - 1] + d.dot(d).sqrt();
    }
    let fits = |k: usize, a: [f64; 3]| clear(st[k].to, a) && (k > 0 || clear(st[0].from, a));
    let mut need: Vec<Option<(f64, f64)>> = vec![None; n];
    let mut last = 0.0;
    for (k, slot) in need.iter_mut().enumerate() {
        if fits(k, UP) {
            continue;
        }
        let best = least_over_spokes(&|a| fits(k, a), cap, last).ok_or(Refusal::Touch(k))?;
        last = best.1;
        *slot = Some(best);
    }
    if need.iter().all(Option::is_none) {
        return Ok(());
    }
    // The bearing: the neighbours' clear bearings, weighted by their lean.
    let (mut lo, mut hi, mut sum) = (0usize, 0usize, [0.0f64; 2]);
    for k in 0..n {
        while hi < n && s[hi] <= s[k] + EASE {
            if let Some((t, b)) = need[hi] {
                sum = [sum[0] + t * b.cos(), sum[1] + t * b.sin()];
            }
            hi += 1;
        }
        while s[lo] < s[k] - EASE {
            if let Some((t, b)) = need[lo] {
                sum = [sum[0] - t * b.cos(), sum[1] - t * b.sin()];
            }
            lo += 1;
        }
        if sum[0].hypot(sum[1]) > 1e-9 {
            bearing[k] = sum[1].atan2(sum[0]);
        }
    }
    fill_gaps(bearing);
    for k in 0..n {
        if let Some((t, b)) = need[k] {
            match least_on(bearing[k], 0.0, cap, &|a| fits(k, a)) {
                Some(on) => theta[k] = on,
                None => (theta[k], bearing[k]) = (t, b),
            }
        }
    }
    // Ease, then confirm: a pose the easing raised onto a lean that
    // touches climbs its own bearing until it clears. Until no pose
    // climbs: each round only raises leans, a climb by at least RES or to
    // the cap, and a pose at the cap that touches refuses by name - so it
    // ends, however many rounds a long run's chain of climbs takes (a
    // fixed count of rounds used to refuse at the run's first station).
    // Then the complete axis must keep to its rate: the easing bounds the
    // lean alone, and a bearing can still swing (#5633 review).
    loop {
        ease(&s, theta);
        let mut raised = false;
        for k in 0..n {
            if theta[k] <= 0.0 || fits(k, pose_of(theta[k], bearing[k])) {
                continue;
            }
            theta[k] = least_on(bearing[k], theta[k], cap, &|a| fits(k, a)).ok_or(Refusal::Touch(k))?;
            raised = true;
        }
        if !raised {
            return too_fast(&s, theta, bearing).map_or(Ok(()), |k| Err(Refusal::Rate(k)));
        }
    }
}

#[cfg(test)]
#[path = "upright_tilt_tests.rs"]
mod tests;
