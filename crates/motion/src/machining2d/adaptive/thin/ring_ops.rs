//! Shared conformal ring orientation, convexity test, bite-mask growth, and
//! smooth ramp-onto-ring polyline helpers.
//!
//! Provenance: clean-room 2D polygon offset and spiral ramping geometry
//! (Held 1991; Held & Spielberger 2009). No vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};

use super::super::front::{densify, dist, len};
use super::join::{nearest_idx, pass_normal};

/// Check if a single-loop region equals its convex hull within 0.1% area.
pub(super) fn is_convex_region(reg: &Region) -> bool {
    if reg.loops().len() != 1 {
        return false;
    }
    let pts: Vec<Point2> = reg.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
    Loop::convex_hull(&pts)
        .ok()
        .flatten()
        .and_then(|h| Region::new(vec![h]).ok())
        .is_some_and(|hull| (hull.area() - reg.area()).abs() <= 1e-3 * hull.area().max(1.0))
}

/// Orient one loop of `part.offset(r + d_k)` for climb/conventional milling.
pub(super) fn conformal_ring(l: &Loop, seg: f64, climb: bool) -> Vec<Point2> {
    let mut v: Vec<Point2> = l.points().to_vec();
    if climb {
        v.reverse();
    }
    densify(&v, seg, true)
}

/// Grow `bites` mask by `hops` samples on each side, stopping outside `domain`.
pub(super) fn grow_inside(bites: &[bool], ring: &[Point2], domain: &Region, hops: usize) -> Vec<bool> {
    let n = bites.len();
    if n == 0 {
        return Vec::new();
    }
    let mut cur = bites.to_vec();
    for _ in 0..hops {
        let mut next = cur.clone();
        for i in 0..n {
            if !domain.contains(ring[i]) {
                continue;
            }
            let prev = (i + n - 1) % n;
            let nxt = (i + 1) % n;
            if cur[prev] || cur[nxt] {
                next[i] = true;
            }
        }
        cur = next;
    }
    cur
}

/// Smoothly ramp across `gap` onto `ring` starting nearest `from`.
pub(super) fn ramp_onto(ring: &[Point2], from: Point2, gap: f64, climb: bool) -> Vec<Point2> {
    if ring.len() < 2 {
        return ring.to_vec();
    }
    let at = nearest_idx(ring, from);
    let walk: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
    let total = len(&walk).max(1e-12);
    let mut acc = 0.0;
    let mut out = Vec::with_capacity(walk.len());
    for i in 0..walk.len() {
        if i > 0 {
            acc += dist(walk[i - 1], walk[i]);
        }
        let n = pass_normal(&walk, i, climb);
        let g = gap * (1.0 - acc / total);
        out.push(Point2::new(walk[i].x + n.x * g, walk[i].y + n.y * g));
    }
    out
}

/// Clip an open polyline to the half-plane `p · n_in >= s_cut`, linearly
/// interpolating crossings so consecutive entry arcs stay strictly monotonic.
pub(super) fn clip_polyline_s_ge(pts: &[Point2], n_in: Point2, s_cut: f64) -> Vec<Point2> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let proj = |p: Point2| p.x * n_in.x + p.y * n_in.y;
    let mut out = Vec::with_capacity(pts.len() + 2);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (sa, sb) = (proj(a), proj(b));
        let in_a = sa >= s_cut;
        let in_b = sb >= s_cut;
        if in_a && in_b {
            if out.is_empty() {
                out.push(a);
            }
            out.push(b);
        } else if !in_a && in_b {
            let t = ((s_cut - sa) / (sb - sa)).clamp(0.0, 1.0);
            let q = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            out.push(q);
            if dist(q, b) > 1e-6 {
                out.push(b);
            }
        } else if in_a && !in_b {
            if out.is_empty() {
                out.push(a);
            }
            let t = ((s_cut - sa) / (sb - sa)).clamp(0.0, 1.0);
            let q = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            if dist(a, q) > 1e-6 {
                out.push(q);
            }
        }
    }
    out
}

/// Flush an active closed conformal spiral, appending a load- and crossing-checked
/// closing ring before committing to `State`.
pub(super) fn flush_closed_spiral(
    st: &mut super::stage0::State<'_>,
    spiral: &mut Vec<Point2>,
    last_ring: &mut Option<Vec<Point2>>,
    sc: (f64, f64),
) -> Result<usize, crate::machining2d::GenError> {
    let mut n = 0usize;
    if let Some(ring) = last_ring.take()
        && ring.len() >= 2
    {
        let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
        let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
        let mut walk_close = Vec::with_capacity(close.len() + 1);
        if let Some(&prev_end) = spiral.last() {
            walk_close.push(prev_end);
        }
        walk_close.extend_from_slice(&close);
        let mut check = spiral.clone();
        check.extend_from_slice(&close);
        if !st.kept.crosses_any(&walk_close) && super::super::first_crossing(std::slice::from_ref(&check)).is_none() {
            let mut trial = st.ras.clone();
            let wk = trial.walk_until(&walk_close, st.read, st.bound + 1e-9);
            if wk.0 <= st.bound + 1e-9 {
                super::join::note_worst(&mut st.worst, wk);
                st.ras = trial;
                spiral.extend(close);
            }
        }
    }
    if spiral.len() >= 2 {
        let path = std::mem::take(spiral);
        for piece in st.kept.split(&path) {
            if piece.len() >= 2 {
                st.erase_sweep(&piece)?;
                st.kept.add(&piece);
                st.passes.push(piece);
                st.pass_scales.push(sc);
                st.tail = Some(0);
                n += 1;
            }
        }
    }
    Ok(n)
}
