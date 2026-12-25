//! Law (a)'s proof that two feeds pass every XY meeting point at different depths (#8220): bisection of both parameter spans (branch and bound) with the second-derivative bound of linear interpolation (public numerical analysis), for a helix linear in Z over its sweep (RS-274 G2/G3 with a Z word, public standard).
//!
//! A pair of descents whose chords cross with overlapping Z bands is a
//! crossing unless the two moves are proven apart over their COMPLETE
//! curves: every point where the XY traces meet, a move's end
//! neighbourhoods included, lies more than [`DESCENT_DEPTH_TOL`] apart in
//! Z. The proof covers the parameter square of the two moves with span
//! pairs, each one dismissed by a sound test: its Z ranges (exact, Z is
//! linear in the parameter) lie more than the tolerance apart, or its
//! curves lie farther apart in XY than their chords plus the most each
//! curve bows off its chord, plus the most each move's own chords at the
//! law's tolerance lie off it (so a post that runs the arc as those
//! chords does not meet the other move at one depth either: the proof
//! covers both the true curves and their chords). A span pair neither
//! test dismisses is
//! halved. A pair still open when it is too small to halve, or when the
//! proof has spent its budget, is not proven: the pair keeps the
//! whole-band reading it had before #8220.

use std::collections::HashMap;
use std::f64::consts::TAU;

use super::crossing_meet::DESCENT_DEPTH_TOL;
use super::laws::dist2_segs;

use crate::cl::Move;
use crate::geo2d::Point2;

/// Span pairs one proof halves at most. Past it the pair is not proven
/// apart and keeps the band.
const PROOF_BUDGET: usize = 1 << 14;

/// A span pair whose spans both measure under this (mm: chord, bow and
/// Z drop) and that still may meet at one depth is not halved again.
const PROOF_MIN: f64 = 1e-7;

/// Slack on the XY reach, mm: over the rounding of a point at any
/// coordinate the verifier reads, and over the 1.5e-8 mm by which
/// `dist2_seg` may read a shorter segment as its first end.
const XY_SLACK: f64 = 1e-6;

/// A feed's true XY trace, at parameter `t` in `0..=1`.
#[derive(Clone, Copy, Debug)]
enum Trace {
    /// A straight move.
    Line { a: Point2, b: Point2 },
    /// An XY arc as `Move::chords` reads it: about `o`, from angle `th0`
    /// through the signed `sweep`, the radius linear in the sweep from
    /// `r0` to `r1` (a circle where they agree, a spiral where not).
    Arc {
        o: Point2,
        th0: f64,
        sweep: f64,
        r0: f64,
        r1: f64,
    },
}

/// A feed's true curve: its XY trace and its Z, linear in the parameter
/// (`Move::segments3`: the stock engines' helix law).
#[derive(Clone, Copy, Debug)]
pub(super) struct Feed {
    xy: Trace,
    z0: f64,
    z1: f64,
    /// The most a chord of the move at the law's tolerance lies off the
    /// trace at one parameter (0 for a straight move). A chord's Z is the
    /// curve's Z at the same parameter (`Move::segments3`), so a pair
    /// whose curves stay farther apart than both moves' `chord` at every
    /// shared depth has chords that do not meet at one depth either.
    chord: f64,
}

impl Feed {
    /// The curve of `m`, or `None` where it cannot be read (a vertical
    /// plane arc, a non-finite end): such a pair keeps the band. The arc
    /// is read as `arc_chords` reads it, and a degenerate one (no radius,
    /// no sweep) as the one straight chord it flattens to. `chord_tol` is
    /// the law's chord tolerance: the chord reach is the larger of it and
    /// the bound on the move's own chords at it (`Move::chords`; the
    /// bound also holds where the chord count is capped).
    pub(super) fn of(m: &Move, chord_tol: f64) -> Option<Feed> {
        if !(m.from.is_finite() && m.to.is_finite()) {
            return None;
        }
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let line = Trace::Line { a, b };
        let xy = match m.arc {
            None => line,
            Some(arc) if arc.plane.is_xy() => {
                let o = arc.center;
                let (r0, r1) = ((a.x - o.x).hypot(a.y - o.y), (b.x - o.x).hypot(b.y - o.y));
                let (t0, t1) = ((a.y - o.y).atan2(a.x - o.x), (b.y - o.y).atan2(b.x - o.x));
                let d = if arc.ccw { t1 - t0 } else { t0 - t1 }.rem_euclid(TAU);
                // A zero-sweep arc (from and to on one ray, a point where
                // they agree in XY) reads as its straight chord, as `arc_chords`.
                if !(o.x.is_finite()
                    && o.y.is_finite()
                    && r0.max(r1) > f64::EPSILON
                    && d.is_finite()
                    && d > 0.0)
                {
                    line
                } else {
                    Trace::Arc {
                        o,
                        th0: t0,
                        sweep: if arc.ccw { d } else { -d },
                        r0,
                        r1,
                    }
                }
            }
            Some(_) => return None,
        };
        let chord = match xy {
            Trace::Line { .. } => 0.0,
            Trace::Arc { sweep, r0, r1, .. } => {
                let n = m.chords(chord_tol).len().max(1) as f64;
                let h = sweep.abs() / n;
                let off = r0.max(r1).hypot(2.0 * (r1 - r0).abs() / sweep.abs()) * h * h / 8.0;
                off.max(chord_tol)
            }
        };
        Some(Feed {
            xy,
            z0: m.from.z,
            z1: m.to.z,
            chord,
        })
    }

    fn at(&self, t: f64) -> Point2 {
        match self.xy {
            Trace::Line { a, b } => Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)),
            Trace::Arc {
                o,
                th0,
                sweep,
                r0,
                r1,
            } => {
                let (th, r) = (th0 + sweep * t, r0 + (r1 - r0) * t);
                Point2::new(o.x + r * th.cos(), o.y + r * th.sin())
            }
        }
    }

    fn z(&self, t: f64) -> f64 {
        self.z0 + t * (self.z1 - self.z0)
    }

    /// The most the trace over `t0..=t1` lies off its chord. For
    /// p(theta) = r(theta) (cos theta, sin theta) with r linear,
    /// |p''| = hypot(r, 2 |dr / dtheta|), and linear interpolation over a
    /// step h errs by at most |p''| h^2 / 8 (valid at any step).
    fn bow(&self, t0: f64, t1: f64) -> f64 {
        match self.xy {
            Trace::Line { .. } => 0.0,
            Trace::Arc { sweep, r0, r1, .. } => {
                let h = sweep.abs() * (t1 - t0);
                let r = (r0 + (r1 - r0) * t0).max(r0 + (r1 - r0) * t1);
                r.hypot(2.0 * (r1 - r0).abs() / sweep.abs()) * h * h / 8.0
            }
        }
    }
}

/// Whether `a` and `b` are proven to pass every XY meeting point more
/// than [`DESCENT_DEPTH_TOL`] apart in Z, over their complete curves and
/// over their chords at the law's tolerance.
/// `false` means not proven (they may share a depth somewhere), never
/// "they cross".
pub(super) fn proven_apart(a: &Feed, b: &Feed) -> bool {
    let mut open = vec![(0.0, 1.0, 0.0, 1.0)];
    let mut budget = PROOF_BUDGET;
    while let Some((s0, s1, u0, u1)) = open.pop() {
        let (za, zb) = ((a.z(s0), a.z(s1)), (b.z(u0), b.z(u1)));
        let gap = (za.0.min(za.1) - zb.0.max(zb.1)).max(zb.0.min(zb.1) - za.0.max(za.1));
        if gap > DESCENT_DEPTH_TOL {
            continue;
        }
        let (p0, p1, q0, q1) = (a.at(s0), a.at(s1), b.at(u0), b.at(u1));
        let (bow_a, bow_b) = (a.bow(s0, s1), b.bow(u0, u1));
        let reach = bow_a + bow_b + a.chord + b.chord + XY_SLACK;
        let d2 = dist2_segs(p0, p1, q0, q1);
        if !d2.is_finite() || !reach.is_finite() {
            return false;
        }
        if d2 > reach * reach {
            continue;
        }
        let size_a = (p1.x - p0.x).hypot(p1.y - p0.y) + bow_a + (za.1 - za.0).abs();
        let size_b = (q1.x - q0.x).hypot(q1.y - q0.y) + bow_b + (zb.1 - zb.0).abs();
        budget = budget.saturating_sub(1);
        if budget == 0 || size_a.max(size_b) < PROOF_MIN {
            return false;
        }
        if size_a >= size_b {
            let m = 0.5 * (s0 + s1);
            open.push((s0, m, u0, u1));
            open.push((m, s1, u0, u1));
        } else {
            let m = 0.5 * (u0 + u1);
            open.push((s0, s1, u0, m));
            open.push((s0, s1, m, u1));
        }
    }
    true
}

/// The proofs of one law run, per move pair: a pair of moves is proven
/// (or not) once, however many of its chord pairs cross.
#[derive(Default)]
pub(super) struct Proofs(HashMap<[usize; 2], bool>);

impl Proofs {
    /// Whether moves `i` and `j` of `moves` are proven apart
    /// ([`proven_apart`]) at chord tolerance `chord_tol` (one per law
    /// run); a move that cannot be read is not.
    pub(super) fn apart(&mut self, moves: &[Move], (i, j): (usize, usize), chord_tol: f64) -> bool {
        let key = [i.min(j), i.max(j)];
        *self.0.entry(key).or_insert_with(|| {
            match (
                moves.get(i).and_then(|m| Feed::of(m, chord_tol)),
                moves.get(j).and_then(|m| Feed::of(m, chord_tol)),
            ) {
                (Some(a), Some(b)) => proven_apart(&a, &b),
                _ => false,
            }
        })
    }
}
