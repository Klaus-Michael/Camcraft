//! #8471: with tabs, "Blend turns" rounds the corners of a contour ring one
//! time, before any level is cut. Provenance: our own rule from the axial
//! depth of cut (each level follows the path of the level above it); the
//! arcs are those of `fillet`, plane geometry; no vendor material.
//!
//! A level that rounds a corner leaves stock in it. Each cut of a tabbed
//! level starts and ends at a tab, and the ride over a tab follows the ring,
//! so rounding each cut by itself left some corners sharp: the tool then went
//! through the stock that all the levels above left there. One rounded ring
//! for the levels, the rides and the tab windows has no such corner.

use std::borrow::Cow;
use std::f64::consts::TAU;

use crate::geo2d::{Loop, Point2};

use super::arcs::{ARC_FIT_TOL, Seg, fit_arcs_sided};
use super::contour_band::PreparedBand;
use super::contour_params::ContourParams;
use super::contour_start::start_at;
use super::fillet::{Legal, Source, Traced, fillet_corners_except};
use super::fillet_tally::{FilletTally, corner_arc_radius};
use super::ring::{dist, walked};

/// The share of the tolerance that a chord of a sampled corner arc stands off
/// the arc, and the bounds on the number of its chords.
const CHORD_SHARE: f64 = 0.05;
const MIN_PIECES: usize = 4;
const MAX_PIECES: usize = 4096;

/// Whether the ring is rounded here, and so not cut by cut.
pub(super) fn whole_ring(p: &ContourParams) -> bool {
    p.blend_turns && p.tab_count > 0
}

/// Whether each cut rounds its own corners.
pub(super) fn each_cut(p: &ContourParams) -> bool {
    p.blend_turns && !whole_ring(p)
}

/// The closed ring `pts` with its corners rounded where [`whole_ring`]
/// holds, else as it is; and what the rounding did. The walk that is rounded
/// starts in the middle of the longest edge, so that no corner is its seam;
/// the ring that comes back starts nearest to the start of `pts`. A corner
/// that `fillet` refuses stays sharp on each level.
pub(super) fn ring(pts: Vec<Point2>, p: &ContourParams, legal: &Legal) -> (Vec<Point2>, FilletTally) {
    let n = pts.len();
    if !whole_ring(p) || n < 3 {
        return (pts, FilletTally::default());
    }
    let edge = |i: usize| (pts[i], pts[(i + 1) % n]);
    let len = |i: &usize| {
        let (a, b) = edge(*i);
        dist(a, b)
    };
    let Some(i) = (0..n).max_by(|a, b| len(a).total_cmp(&len(b))) else {
        return (pts, FilletTally::default());
    };
    let (a, b) = edge(i);
    let mut open = start_at(&pts, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
    open.push(open[0]);
    // A radius that the door of the operation refuses rounds nothing.
    let rho = corner_arc_radius(p.blend_radius, p.tool_diameter).unwrap_or(0.0);
    let walk = fit_arcs_sided(&open, p.tolerance, legal.air_left);
    let (round, tally, trace) = fillet_corners_except(&walk, open[0], rho, p.tolerance, legal, &|_| false);
    if tally.rounded == 0 {
        return (pts, tally);
    }
    let mut out = points(&open, &round, &trace, p.tolerance);
    // The start was put in the middle of an edge: the ring closes over it.
    out.pop();
    (start_at(&out[1..], pts[0]), tally)
}

/// The closed rings that the level links of `band` descend on: the rounded
/// ones where [`whole_ring`] holds, else the planned ones. A rounded ring is
/// shorter, so a ramp that counts its laps on the sharp ring is too steep.
pub(super) fn plan<'a>(band: &'a PreparedBand, p: &ContourParams, legal: &Legal) -> Cow<'a, [Vec<Point2>]> {
    if !whole_ring(p) {
        return Cow::Borrowed(&band.plan);
    }
    let closed = |l: &Loop| {
        let (mut pts, _) = ring(walked(l.points(), p.climb == legal.inside, legal.inside), p, legal);
        pts.extend(pts.first().copied());
        pts
    };
    Cow::Owned(band.loops.iter().map(closed).collect())
}

/// The rounded walk `round` of the ring `open` as points. A wall keeps the
/// points that the ring has there, also where the fit read an arc: each cut
/// fits the ring again, and a wall sampled in small steps would read as short
/// lines. Only a corner arc, one that `trace` names, gets points of its own.
fn points(open: &[Point2], round: &[Seg], trace: &[Traced], tol: f64) -> Vec<Point2> {
    let tol = if tol.is_finite() && tol > 0.0 { tol } else { ARC_FIT_TOL };
    let mut trace = trace.iter().peekable();
    let mut out = vec![open[0]];
    // `from`: where the ring stood before a corner moved the end of a piece.
    let (mut at, mut from, mut next) = (open[0], open[0], 0);
    for seg in round {
        let (center, ccw, to) = match seg {
            Seg::Line(qs) => {
                out.extend(qs.iter().copied());
                at = qs.last().copied().unwrap_or(at);
                from = at;
                continue;
            }
            Seg::Arc { center, ccw, to } => (*center, *ccw, *to),
        };
        let traced = trace.next_if(|t| t.to == to && t.center == center);
        let arc = Turn { at, center, ccw, to };
        let end = match traced.map(|t| &t.source) {
            Some(Source::Corner(v)) => {
                arc.sample(tol, &mut out);
                *v
            }
            Some(Source::Trimmed(v)) => arc.wall(open, &mut next, from, *v, tol, &mut out),
            None => arc.wall(open, &mut next, from, to, tol, &mut out),
        };
        out.push(to);
        (at, from) = (to, end);
    }
    out
}

/// One arc of the rounded walk, from `at` to `to`.
struct Turn {
    at: Point2,
    center: Point2,
    ccw: bool,
    to: Point2,
}

impl Turn {
    /// The angle from the start to `q`, in the direction of travel.
    fn angle(&self, q: Point2) -> f64 {
        let a = |p: Point2| (p.y - self.center.y).atan2(p.x - self.center.x);
        let d = if self.ccw { a(q) - a(self.at) } else { a(self.at) - a(q) };
        d.rem_euclid(TAU)
    }

    /// Points between the ends, so close that a chord stands off the arc by
    /// a small part of `tol`: a later fit reads the same arc.
    fn sample(&self, tol: f64, out: &mut Vec<Point2>) {
        let (rad, sweep) = (dist(self.at, self.center), self.angle(self.to));
        let step = (8.0 * tol * CHORD_SHARE / rad).sqrt();
        if !(rad.is_finite() && sweep.is_finite() && step > 0.0) {
            return;
        }
        let k = ((sweep / step).ceil() as usize).clamp(MIN_PIECES, MAX_PIECES);
        let a0 = (self.at.y - self.center.y).atan2(self.at.x - self.center.x);
        let dir = if self.ccw { 1.0 } else { -1.0 };
        for i in 1..k {
            let a = a0 + dir * sweep * i as f64 / k as f64;
            out.push(Point2::new(self.center.x + rad * a.cos(), self.center.y + rad * a.sin()));
        }
    }

    /// The points of the ring from `from` to `v` that stand between the ends
    /// of this arc; `next` is the place of the last one. Returns `v`.
    fn wall(&self, open: &[Point2], next: &mut usize, from: Point2, v: Point2, tol: f64, out: &mut Vec<Point2>) -> Point2 {
        let find = |i: usize, q: Point2| open.iter().skip(i).position(|&p| p == q).map(|k| i + k);
        let run = find(*next, from).and_then(|i| find(i + 1, v).map(|j| (i, j)));
        let Some((i, j)) = run else {
            // Not a run of the ring: the arc itself is the truth.
            self.sample(tol, out);
            return v;
        };
        *next = j;
        let sweep = self.angle(self.to);
        out.extend(open[i + 1..j].iter().copied().filter(|&q| self.angle(q) < sweep && dist(q, self.at) > tol && dist(q, self.to) > tol));
        v
    }
}
