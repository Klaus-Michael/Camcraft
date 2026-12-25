//! The user's start and exit points on the flat Circular (#3325, the
//! Circular slice of #1448). A pick is a wish read as a ray from the
//! circle's centre: it never moves a ring and never replaces a check.
//!
//! - **Start:** the first ring of the pass order starts on the start ray.
//!   Each next ring starts on the opposite ray, as the tangent links
//!   between rings need (#5872).
//! - **Exit:** the last ring of the pass order cuts its full turn, then
//!   runs on in the cut direction to the exit ray. This runs on the last
//!   level only. A ring that already ends on that ray gets no extra arc.
//!
//! A ray is seated on the cutter-centre disk's own vertex grid (512 steps
//! of a turn), so every ring vertex stays a vertex of the disk that
//! certifies the dives and links. What a pick cannot keep is refused by
//! name: a point that is not finite, one at the centre (no direction), one
//! outside the circle, and any pick on a vault Circular (its rings are cut
//! one by one; a pick there is a later slice). No pick is the old path,
//! byte for byte.
//!
//! Provenance: first principles - polar angle about a centre and the arc of
//! a circle; the chosen entry and exit position is the common vocabulary of
//! published CAM practice. No vendor material consulted.

use std::f64::consts::PI;

use crate::geo2d::Point2;
use crate::ring_zig::MIN_ARC_CHORD;

use super::super::arcs::{ARC_FIT_TOL, Seg};
use super::super::face::GenError;
use super::{CircularParams, RING_MAX_CHORDS, ring_chords, ring_loop, ring_walk};

/// The note of a pick whose Z the Circular does not read.
pub const CIRCULAR_PICK_Z_UNREAD: &str =
    "start / exit point: the Circular reads the X and Y of a pick as a ray from the circle's centre, so the pick's Z is not read";

/// Room for a pick that stands on the circle's rim or its centre (mm).
const EDGE: f64 = 1e-6;

/// The user's picks of one Circular, in the operation's XY.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CircularPicks {
    pub start: Option<Point2>,
    pub exit: Option<Point2>,
    /// A pick stated a Z, which this kind does not read.
    pub z_unread: bool,
}

impl CircularPicks {
    /// No pick of either role.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.exit.is_none()
    }
}

/// The picks as steps of the disk's vertex grid.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Seat {
    start: Option<usize>,
    exit: Option<usize>,
}

/// The rings of the flat walk, and the last ring's variant that runs on to
/// the exit ray (`None` when no exit pick changes the last ring).
pub(super) struct Rings {
    pub passes: Vec<Vec<Point2>>,
    pub runs: Vec<Vec<Seg>>,
    exit: Option<(Vec<Point2>, Vec<Seg>)>,
}

impl Rings {
    /// Is there a last-level variant?
    pub fn has_exit(&self) -> bool {
        self.exit.is_some()
    }

    /// The passes and runs of one level: the exit variant on the last one.
    pub fn level(&self, last_level: bool) -> (Vec<Vec<Point2>>, Vec<Vec<Seg>>) {
        let (mut passes, mut runs) = (self.passes.clone(), self.runs.clone());
        if let (true, Some((poly, segs)), Some(pass), Some(run)) = (last_level, &self.exit, passes.last_mut(), runs.last_mut()) {
            *pass = poly.clone();
            *run = segs.clone();
        }
        (passes, runs)
    }
}

/// Seat the picks, or refuse them by name.
///
/// # Errors
/// A pick on a vault Circular, a point that is not finite, at the centre,
/// or outside the circle.
pub(super) fn plan(p: &CircularParams, picks: &CircularPicks) -> Result<Seat, GenError> {
    if picks.is_empty() {
        return Ok(Seat::default());
    }
    if p.vault {
        return Err(GenError::Invalid(
            "Circular: a start or exit point is not taken on a vault Circular yet - its rings are cut one by one; clear it on this operation".into(),
        ));
    }
    let one = |q: Option<Point2>, word: &str| q.map(|q| seat_of(p, q, word)).transpose();
    Ok(Seat { start: one(picks.start, "start")?, exit: one(picks.exit, "exit")? })
}

/// Steps of the vertex grid in one turn, and one step as an angle.
const GRID: usize = RING_MAX_CHORDS;
const STEP: f64 = 2.0 * PI / GRID as f64;

fn seat_of(p: &CircularParams, q: Point2, word: &str) -> Result<usize, GenError> {
    if !(q.x.is_finite() && q.y.is_finite()) {
        return Err(GenError::Invalid(format!("Circular: the {word} point is not a finite point - clear it or set it again")));
    }
    let (dx, dy) = (q.x - p.center.x, q.y - p.center.y);
    let rho = dx.hypot(dy);
    if rho <= EDGE {
        return Err(GenError::Invalid(format!(
            "Circular: the {word} point is at the circle's centre and has no direction - move it off the centre"
        )));
    }
    if rho > p.radius + EDGE {
        return Err(GenError::Invalid(format!(
            "Circular: the {word} point ({:.3}, {:.3}) lies outside the circle of radius {:.3} - move it inside",
            q.x, q.y, p.radius
        )));
    }
    let steps = (dy.atan2(dx) / STEP).round();
    // `steps` is within +-GRID/2: the cast cannot overflow.
    Ok((steps as i64).rem_euclid(GRID as i64) as usize)
}

/// The ring polygon of [`ring_loop`], starting `at` grid steps from +X.
fn ring_loop_at(center: Point2, rho: f64, climb: bool, at: usize) -> Vec<Point2> {
    let n = ring_chords(rho, ARC_FIT_TOL);
    let sgn = if climb { 1.0 } else { -1.0 };
    let mut pts: Vec<Point2> = (0..n)
        .map(|j| {
            let t = at as f64 * STEP + sgn * 2.0 * PI * j as f64 / n as f64;
            Point2::new(center.x + rho * t.cos(), center.y + rho * t.sin())
        })
        .collect();
    if let Some(&s) = pts.first() {
        pts.push(s);
    }
    pts
}

/// The rings `0..=last` in the order of `Pass starts at`, seated by `seat`.
pub(super) fn rings(p: &CircularParams, rc: f64, last: usize, seat: &Seat) -> Rings {
    let (mut passes, mut runs): (Vec<Vec<Point2>>, Vec<Vec<Seg>>) = (Vec::new(), Vec::new());
    let (mut at, mut rho_last) = (0, rc);
    for index in 0..=last {
        let k = if p.pass_start == super::PassStart::Inside { last - index } else { index };
        let rho = rc - p.stepover * k as f64;
        if rho <= 0.0 {
            continue;
        }
        // #5872: alternate the start ray by emitted ring order so
        // consecutive rings connect by a tangent half-circle arc.
        let odd = !passes.len().is_multiple_of(2);
        let ring = match seat.start {
            Some(s) => {
                at = (s + if odd { GRID / 2 } else { 0 }) % GRID;
                ring_loop_at(p.center, rho, p.climb, at)
            }
            None => {
                at = if odd { GRID / 2 } else { 0 };
                ring_loop(p.center, rho, p.climb, if odd { ring_chords(rho, ARC_FIT_TOL) / 2 } else { 0 }, ARC_FIT_TOL)
            }
        };
        rho_last = rho;
        runs.push(ring_walk(p.center, &ring, p.climb));
        passes.push(ring);
    }
    let exit = seat.exit.and_then(|e| run_on(p, rho_last, passes.last()?, at, e));
    Rings { passes, runs, exit }
}

/// The last ring's polygon and cut with its run on from its start (grid
/// step `u`) to the exit ray `e`, in the cut direction.
fn run_on(p: &CircularParams, rho: f64, ring: &[Point2], u: usize, e: usize) -> Option<(Vec<Point2>, Vec<Seg>)> {
    let d = if p.climb { (e + GRID - u) % GRID } else { (u + GRID - e) % GRID };
    if d == 0 {
        return None;
    }
    let sgn = if p.climb { 1.0 } else { -1.0 };
    let at = |steps: f64| {
        let t = (u as f64 + sgn * steps) * STEP;
        Point2::new(p.center.x + rho * t.cos(), p.center.y + rho * t.sin())
    };
    let n = ring_chords(rho, ARC_FIT_TOL);
    let step = (GRID / n).max(1);
    let mut poly = ring.to_vec();
    let mut k = step;
    while k < d {
        poly.push(at(k as f64));
        k += step;
    }
    let end = at(d as f64);
    poly.push(end);
    let mut segs = ring_walk(p.center, ring, p.climb);
    let from = *ring.first()?;
    let pieces = if d > GRID / 2 { vec![at(d as f64 / 2.0), end] } else { vec![end] };
    let (mut prev, mut arcs) = (from, true);
    for q in &pieces {
        arcs &= (q.x - prev.x).hypot(q.y - prev.y) >= MIN_ARC_CHORD;
        prev = *q;
    }
    if arcs {
        segs.extend(pieces.into_iter().map(|to| Seg::Arc { center: p.center, ccw: p.climb, to }));
    } else {
        segs.push(Seg::Line(poly.get(ring.len()..)?.to_vec()));
    }
    Some((poly, segs))
}
