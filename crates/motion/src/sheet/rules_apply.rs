//! Lay the path rules of [`super::rules`] onto one contour's lit pieces
//! (#4583): each rule and action point becomes an interval of arc
//! length along the cut; the pieces are split at the interval ends (a
//! line at its fraction, an arc at its fraction of the sweep about the
//! same centre), and each piece takes the slowest factor, the THC lock
//! and the signals of the intervals it lies in.
//!
//! Provenance: see `super::rules` (LinuxCNC Plasma Primer, SheetCam's
//! plasma manual, behaviour only). The arc length and the split are
//! plain circle geometry. Our own code.

use std::f64::consts::TAU;

use crate::cl::{Signal, SignalSpan};
use crate::geo2d::Point2;

use super::corner::Detour;
use super::lead::Piece;
use super::ring::dist;
use super::rules::PathRules;

/// A boundary closer than this to a piece's end (mm) does not split it.
pub(super) const SPLIT_EPS: f64 = 1e-3;

/// One contour's lit stretch, as the rules read it: where it starts,
/// its pieces, the arc-length range of the contour proper (after the
/// lead-in, before the lead-out), whether the small-hole rule cut it,
/// the part contour it follows (the corners are read there) and the
/// length of one lap of the ring it rides.
pub struct Stretch<'a> {
    pub start: Point2,
    pub pieces: &'a [Piece],
    pub ride: (f64, f64),
    pub small: bool,
    pub nominal: &'a [Point2],
    pub closed: bool,
    /// The length of one lap of the ring the ride walks (0 for a run).
    pub lap: f64,
    /// The corner loops on the ride (#4584), by arc length along the
    /// stretch, in ride order; empty for a ride with no loop.
    pub detours: Vec<Detour>,
}

/// What holds over `[from, to]` mm of the stretch.
#[derive(Clone, Debug, PartialEq)]
pub struct Interval {
    pub from: f64,
    pub to: f64,
    pub feed: f64,
    pub thc: bool,
    pub signal: Option<String>,
}

/// One piece of the split cut and what holds over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked {
    pub piece: Piece,
    pub feed: f64,
    pub thc: bool,
    pub signals: Vec<String>,
    /// #5053: the torch stands still for this many seconds at the
    /// piece's end (a ruled corner).
    pub dwell: Option<f64>,
}

fn sweep(from: Point2, to: Point2, c: Point2, ccw: bool) -> f64 {
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let a1 = (to.y - c.y).atan2(to.x - c.x);
    let d = if ccw { a1 - a0 } else { a0 - a1 }.rem_euclid(TAU);
    if d <= 1e-12 { TAU } else { d }
}

/// The length of `q` when it starts at `from`.
#[must_use]
pub fn piece_len(from: Point2, q: Piece) -> f64 {
    match q {
        Piece::Line(to) => dist(from, to),
        Piece::Arc { to, center, ccw } => dist(from, center) * sweep(from, to, center, ccw),
    }
}

/// The point at fraction `t` of `q` from `from`.
fn point_at(from: Point2, q: Piece, t: f64) -> Point2 {
    match q {
        Piece::Line(to) => Point2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
        Piece::Arc { to, center, ccw } => {
            let a = sweep(from, to, center, ccw) * t * if ccw { 1.0 } else { -1.0 };
            let (dx, dy) = (from.x - center.x, from.y - center.y);
            Point2::new(center.x + dx * a.cos() - dy * a.sin(), center.y + dx * a.sin() + dy * a.cos())
        }
    }
}

/// The nearest point of `q` (from `from`) to `p`: (fraction, distance).
fn foot(from: Point2, q: Piece, p: Point2) -> (f64, f64) {
    match q {
        Piece::Line(to) => {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let dd = dx * dx + dy * dy;
            let t = if dd > 0.0 { (((p.x - from.x) * dx + (p.y - from.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
            (t, dist(point_at(from, q, t), p))
        }
        Piece::Arc { to, center, ccw } => {
            let sw = sweep(from, to, center, ccw);
            let at = sweep(from, p, center, ccw).rem_euclid(TAU);
            let mut best = [(0.0, dist(from, p)), (1.0, dist(to, p))];
            best.sort_by(|a, b| a.1.total_cmp(&b.1));
            if at < sw && dist(p, center) > 0.0 {
                let t = at / sw;
                let d = dist(point_at(from, q, t), p);
                if d < best[0].1 {
                    return (t, d);
                }
            }
            best[0]
        }
    }
}

impl Stretch<'_> {
    /// Each piece's start point and its arc-length range.
    fn spans(&self) -> Vec<(Point2, f64, f64)> {
        let mut out = Vec::with_capacity(self.pieces.len());
        let (mut at, mut s) = (self.start, 0.0);
        for q in self.pieces {
            let l = piece_len(at, *q);
            out.push((at, s, s + l));
            at = q.to();
            s += l;
        }
        out
    }

    #[must_use]
    pub fn total(&self) -> f64 {
        self.spans().last().map_or(0.0, |s| s.2)
    }

    /// The arc length of the point of the stretch nearest `p` within
    /// `[lo, hi]`, and how far `p` stands from it.
    #[must_use]
    pub fn project(&self, p: Point2, (lo, hi): (f64, f64)) -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64)> = None;
        for ((from, a, b), q) in self.spans().into_iter().zip(self.pieces) {
            if b < lo - SPLIT_EPS || a > hi + SPLIT_EPS {
                continue;
            }
            let (t, d) = foot(from, *q, p);
            let s = (a + t * (b - a)).clamp(lo, hi);
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((s, d));
            }
        }
        best
    }
}

/// The included angle (degrees) at each corner of the part contour.
pub(super) fn corners(nominal: &[Point2], closed: bool) -> Vec<(Point2, f64)> {
    let n = nominal.len();
    let range = if closed { 0..n } else { 1..n.saturating_sub(1) };
    let mut out = Vec::new();
    for i in range {
        let (p, v, q) = (nominal[(i + n - 1) % n], nominal[i], nominal[(i + 1) % n]);
        let (a, b) = (Point2::new(p.x - v.x, p.y - v.y), Point2::new(q.x - v.x, q.y - v.y));
        let (la, lb) = (a.x.hypot(a.y), b.x.hypot(b.y));
        if la <= 1e-9 || lb <= 1e-9 {
            continue;
        }
        let cos = ((a.x * b.x + a.y * b.y) / (la * lb)).clamp(-1.0, 1.0);
        out.push((v, cos.acos().to_degrees()));
    }
    out
}

/// The intervals the rules lay on one stretch (action points excluded:
/// the caller assigns each to its nearest stretch). Also returns the
/// count of corners slowed.
#[must_use]
pub fn rule_intervals(r: &PathRules, st: &Stretch) -> (Vec<Interval>, usize) {
    let total = st.total();
    let (r0, r1) = st.ride;
    let mut out = Vec::new();
    let mut iv = |from: f64, to: f64, feed: f64, thc: bool| {
        let (from, to) = (from.clamp(0.0, total), to.clamp(0.0, total));
        if to > from {
            out.push(Interval { from, to, feed, thc, signal: None });
        }
    };
    if st.small && r.small_hole_thc_lock {
        iv(0.0, total, 1.0, true);
    }
    if let Some(l) = &r.lead_in {
        iv(0.0, r0, l.feed, l.thc_lock);
    }
    if let Some(e) = &r.cut_end {
        iv(r1 - e.distance, total, e.feed, e.thc_lock);
    }
    let mut hits = 0;
    if let Some(c) = &r.corner {
        for (v, ang) in corners(st.nominal, st.closed) {
            if ang >= c.angle {
                continue;
            }
            if st.closed && !st.detours.is_empty() {
                let Some(hit) = looped_corner(st, v) else { continue };
                hits += 1;
                for (from, to) in hit {
                    if to + c.after > r0 && from - c.before < r1 {
                        iv(from - c.before, to + c.after, c.feed, c.thc_lock);
                    }
                }
                continue;
            }
            let Some((s, _)) = st.project(v, (r0, r1)) else { continue };
            hits += 1;
            iv(s - c.before, s + c.after, c.feed, c.thc_lock);
            // A closed contour's ride laps its ring: a corner near the
            // seam (or under a run-on past the start) is met again one
            // lap before or after. Out-of-range copies clamp away.
            if st.closed && st.lap > 0.0 {
                for k in [-1.0, 1.0] {
                    let at = s + k * st.lap;
                    if at + c.after > r0 && at - c.before < r1 {
                        iv(at - c.before, at + c.after, c.feed, c.thc_lock);
                    }
                }
            }
        }
    }
    (out, hits)
}

/// The passes of a closed ride with corner loops (#4584) over the part
/// corner `v`, each as the arc-length range `[from, to]` where it meets
/// the corner. The ride of one lap with its loops is `lap` plus each
/// loop's extra long, and it repeats after that length; the run-on past
/// it (the overcut, or the run-on to an exit pick) rides the plain ring,
/// where the corner stands the extra of each loop before it nearer. A
/// looped corner is met over its whole loop, from the ring to the ring.
fn looped_corner(st: &Stretch, v: Point2) -> Option<Vec<(f64, f64)>> {
    let r0 = st.ride.0;
    let looped = st.lap + st.detours.iter().map(|d| d.extra).sum::<f64>();
    let end = (r0 + looped).min(st.ride.1);
    // The ride of one lap only: the run-on passes the plain ring, nearer
    // the corner than a loop's straight legs, and is placed from this.
    let (s, _) = st.project(v, (r0, end))?;
    let at = st.detours.iter().find(|d| d.from - SPLIT_EPS <= s && s <= d.to + SPLIT_EPS);
    let (from, to) = at.map_or((s, s), |d| (d.from, d.to));
    // The run-on rides the plain ring: the join is `extra` shorter, and
    // each loop before it is laid there no more.
    let before: f64 = st.detours.iter().filter(|d| d.to <= from + SPLIT_EPS).map(|d| d.extra).sum();
    let own = at.map_or(0.0, |d| d.extra);
    let (on_from, on_to) = (from + looped - before, to + looped - before - own);
    Some(vec![(from, to), (from - looped, to - looped), (on_from, on_to)])
}

/// Split the stretch at every interval end and mark each piece with
/// the slowest factor, the lock and the signals of the intervals that
/// hold over its middle.
#[must_use]
pub fn split(st: &Stretch, ivs: &[Interval]) -> Vec<Marked> {
    split_dwelling(st, ivs, &[])
}

/// [`split`], and split at each dwell's arc length too (#5053): the
/// piece that ends there carries the dwell. A dwell no piece ends at
/// (the stretch's start) is left out; the caller counts them.
#[must_use]
pub fn split_dwelling(st: &Stretch, ivs: &[Interval], dwells: &[(f64, f64)]) -> Vec<Marked> {
    let mut cuts: Vec<f64> = ivs.iter().flat_map(|i| [i.from, i.to]).chain(dwells.iter().map(|d| d.0)).collect();
    cuts.sort_by(f64::total_cmp);
    let mut placed = vec![false; dwells.len()];
    let mut out = Vec::new();
    for ((from, a, b), q) in st.spans().into_iter().zip(st.pieces) {
        let mut ts: Vec<f64> =
            cuts.iter().filter(|&&c| c > a + SPLIT_EPS && c < b - SPLIT_EPS).map(|c| (c - a) / (b - a)).collect();
        ts.push(1.0);
        let mut t0 = 0.0;
        for t in ts {
            let to = if t >= 1.0 { q.to() } else { point_at(from, *q, t) };
            let piece = match *q {
                Piece::Line(_) => Piece::Line(to),
                Piece::Arc { center, ccw, .. } => Piece::Arc { to, center, ccw },
            };
            let mid = a + (t0 + t) * 0.5 * (b - a);
            let end = a + t * (b - a);
            let dwell = dwells.iter().zip(placed.iter_mut()).find(|(d, p)| !**p && (d.0 - end).abs() <= SPLIT_EPS).map(|(d, p)| {
                *p = true;
                d.1
            });
            let on: Vec<&Interval> = ivs.iter().filter(|i| i.from <= mid && mid <= i.to).collect();
            let mut signals: Vec<String> = on.iter().filter_map(|i| i.signal.clone()).collect();
            signals.sort();
            signals.dedup();
            out.push(Marked {
                piece,
                feed: on.iter().map(|i| i.feed).fold(1.0, f64::min),
                thc: on.iter().any(|i| i.thc),
                signals,
                dwell,
            });
            t0 = t;
        }
    }
    out
}

/// The signal spans of one contour: `laid` pairs each marked piece with
/// the range of moves `[first, end)` it laid down.
#[must_use]
pub fn signal_spans(laid: &[(usize, usize, &Marked)]) -> Vec<SignalSpan> {
    let mut keys: Vec<Signal> = Vec::new();
    if laid.iter().any(|l| l.2.thc) {
        keys.push(Signal::ThcLock);
    }
    for l in laid {
        for s in &l.2.signals {
            let k = Signal::Named(s.clone());
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    let mut out = Vec::new();
    for k in keys {
        let has = |m: &Marked| match &k {
            Signal::ThcLock => m.thc,
            Signal::Named(n) => m.signals.contains(n),
        };
        let mut run: Option<(usize, usize)> = None;
        for &(first, end, m) in laid {
            if has(m) && end > first {
                run = Some(run.map_or((first, end - 1), |(f, _)| (f, end - 1)));
            } else if !has(m)
                && let Some((f, l)) = run.take()
            {
                out.push(SignalSpan { first: f, last: l, signal: k.clone() });
            }
        }
        if let Some((f, l)) = run {
            out.push(SignalSpan { first: f, last: l, signal: k.clone() });
        }
    }
    out
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
