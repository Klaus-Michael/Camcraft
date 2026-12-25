//! A level flat cut read side-on (#7363): with the tool axis level in
//! the carried frame, every ray of a side-on read runs at one height of
//! the cut's own frame. Between the floor and the flank top the cut's
//! solid has one section, the path swept by the tool disc, so a ray's
//! removal is that section's chord (in closed form), and a region's rays
//! share every removal whose rectangle the section holds.
//!
//! Provenance: circle-line intersections; the circle-point distance law
//! (a point at a bearing inside an arc is nearest the arc point on its
//! own bearing, any other point is nearest an end); the convex capsule
//! and the rectangle-in-arc-sweep test the upright prune already uses.

use std::f64::consts::TAU;

use super::carry_boundary_prune::{box_in_arc_sweep, cut_current_bounds, dist2d_seg};
use super::carry_capsule::capsule;
use super::carry_history::{Cut, History, Shape, Span};
use super::carry_spans::minus;
use super::dexel_arc::ArcSweep;
use super::field_arc::{ArcKind, ArcPiece};
use super::field_solid::RevKind;
use super::field_sweep::Sweep;
use crate::geometry::Point3;

/// A level flat end mill's arc section: the arc swept by the tool disc
/// of radius `r`, from the floor up to the flank top.
pub(super) struct LevelFlatArc {
    sweep: ArcSweep,
    r: f64,
    floor: f64,
    flank: f64,
}

impl Cut {
    /// A level flat arc piece read side-on: what its exact chord keeps of
    /// `span` along the ray `p + t direction`. Bisection cannot settle a
    /// ray running in the piece's floor plane (every point of it is the
    /// same hair outside) before its budget is spent. `None` for any other
    /// cut, which keeps the bisection.
    pub(super) fn level_flat_keep(&self, span: Span, p: Point3, direction: [f64; 3]) -> Option<Vec<Span>> {
        let Shape::Sweep(s) = &self.shape else { return None };
        let Sweep::Arc(piece) = s.as_ref() else { return None };
        let section = LevelFlatArc::of(piece)?;
        Some(section.chord(p, direction).into_iter().fold(vec![span], minus))
    }
}

impl LevelFlatArc {
    /// The section of one arc piece: its own arc, the tool disc, the floor
    /// and the flank top. `None` for a helical piece or another tool.
    fn of(piece: &ArcPiece) -> Option<LevelFlatArc> {
        let ArcKind::Rev(RevKind::Flat { r, flank }) = &piece.kind else { return None };
        if !piece.level() || !(*r > 0.0 && r.is_finite() && flank.is_finite()) {
            return None;
        }
        let sweep = ArcSweep {
            ox: piece.ox,
            oy: piece.oy,
            rad: piece.rad,
            a0: piece.b0,
            dir: piece.dir,
            span: piece.span,
            from: piece.p0,
            to: piece.p1,
        };
        Some(LevelFlatArc { sweep, r: *r, floor: piece.z0, flank: *flank })
    }

    /// Removal along the level ray `p + t d` (`d` level and unit, in the
    /// arc's own frame): the two end discs and the ring. On the floor or
    /// the flank top nothing is removed: the tie is material, as
    /// `flat_tie` keeps it.
    fn chord(&self, p: Point3, d: [f64; 3]) -> Vec<Span> {
        if !self.between(p.z) {
            return Vec::new();
        }
        let mut parts: Vec<Span> = [self.sweep.from, self.sweep.to].into_iter().filter_map(|c| self.disc(c, p, d)).collect();
        parts.extend(self.ring(p, d));
        merged(parts)
    }

    fn between(&self, z: f64) -> bool {
        z > self.floor && z < self.floor + self.flank
    }

    /// The tool disc at `c` along the ray.
    fn disc(&self, c: Point3, p: Point3, d: [f64; 3]) -> Option<Span> {
        let (t, e) = foot(c, p, d);
        (e < self.r).then(|| {
            let h = (self.r * self.r - e * e).sqrt();
            (t - h, t + h)
        })
    }

    /// The annulus `|rho - rad| <= r` over the arc's bearings, along the ray.
    fn ring(&self, p: Point3, d: [f64; 3]) -> Vec<Span> {
        let (sw, r) = (&self.sweep, self.r);
        let (t0, e) = foot(Point3::new(sw.ox, sw.oy, 0.0), p, d);
        let outer = sw.rad + r;
        if e > outer {
            return Vec::new();
        }
        let o = (outer * outer - e * e).sqrt();
        let inner = (sw.rad - r).max(0.0);
        let mut marks = vec![t0 - o, t0, t0 + o];
        if e < inner {
            let i = (inner * inner - e * e).sqrt();
            marks.extend([t0 - i, t0 + i]);
        }
        // Where the ray crosses the bearing lines of the arc's ends.
        for b in [sw.a0, sw.a0 + sw.dir * sw.span] {
            let (ux, uy) = (b.cos(), b.sin());
            let den = d[0] * uy - d[1] * ux;
            if den != 0.0 {
                let t = -((p.x - sw.ox) * uy - (p.y - sw.oy) * ux) / den;
                if t > t0 - o && t < t0 + o {
                    marks.push(t);
                }
            }
        }
        marks.sort_by(f64::total_cmp);
        let inside = |t: f64| {
            let (qx, qy) = (p.x + t * d[0] - sw.ox, p.y + t * d[1] - sw.oy);
            let rho = qx.hypot(qy);
            rho > 0.0 && (rho - sw.rad).abs() <= r && (sw.dir * (qy.atan2(qx) - sw.a0)).rem_euclid(TAU) <= sw.span
        };
        merged(marks.windows(2).filter(|w| w[1] > w[0] && inside((w[0] + w[1]) * 0.5)).map(|w| (w[0], w[1])).collect())
    }
}

/// The ray parameter nearest `c` and the ray's distance from it.
fn foot(c: Point3, p: Point3, d: [f64; 3]) -> (f64, f64) {
    let (vx, vy) = (p.x - c.x, p.y - c.y);
    (-(vx * d[0] + vy * d[1]), (vx * d[1] - vy * d[0]).abs())
}

fn merged(mut parts: Vec<Span>) -> Vec<Span> {
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::new();
    for (lo, hi) in parts {
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

fn shared(a: &[Span], b: &[Span]) -> Vec<Span> {
    a.iter()
        .flat_map(|&(lo, hi)| b.iter().filter_map(move |&(l, h)| { let s = (lo.max(l), hi.min(h)); (s.0 < s.1).then_some(s) }))
        .collect()
}

/// The local axis a side-on cut's rays run along (0 = X, 1 = Y), when
/// world Z is one of its local level axes.
fn ray_axis(cut: &Cut) -> Option<usize> {
    let q = cut.frame.q[2];
    if q[0].abs() == 1.0 && q[1] == 0.0 {
        Some(0)
    } else if q[1].abs() == 1.0 && q[0] == 0.0 {
        Some(1)
    } else {
        None
    }
}

/// The world-Z interval a side-on level flat cut removes along every ray
/// of the region `x` x `y`, read at one stencil offset at a time (an
/// eroded point loses what any one offset loses). Its local `w` interval
/// is the section's chord shared by the region's extreme lines, kept once
/// the rectangle it spans over the region is proven inside the section:
/// the capsule's corners for a line, the arc sweep's rectangle test for
/// an XY arc (the whole move's arc: its pieces together remove it).
pub(super) fn side_uniform_remove(cut: &Cut, x: (f64, f64), y: (f64, f64), offsets: &[(f64, f64)]) -> Option<Span> {
    let w_ax = ray_axis(cut)?;
    let m = &cut.profile.motion;
    let r = cut.profile.radius;
    if !(r.is_finite() && r > 0.0) || m.from.z != m.to.z {
        return None;
    }
    let arc = match m.arc {
        None => None,
        Some(a) if a.plane.is_xy() => {
            let Shape::Sweep(s) = &cut.shape else { return None };
            let Sweep::Arc(piece) = s.as_ref() else { return None };
            let own = LevelFlatArc::of(piece)?;
            Some(LevelFlatArc { sweep: ArcSweep::of(m, a)?, ..own })
        }
        Some(_) => return None,
    };
    let z_cut = m.from.z;
    if !reachable(cut, w_ax, arc.as_ref(), x, y, offsets) {
        return None;
    }
    let dw = if w_ax == 0 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let at = |w: f64, h: f64, z: f64| if w_ax == 0 { Point3::new(w, h, z) } else { Point3::new(h, w, z) };
    let holds = |w: Span, h: Span| {
        let (a, b) = (at(w.0, h.0, 0.0), at(w.1, h.1, 0.0));
        let (rx, ry) = ((a.x.min(b.x), a.x.max(b.x)), (a.y.min(b.y), a.y.max(b.y)));
        match &arc {
            Some(arc) => box_in_arc_sweep(&arc.sweep, r, rx, ry),
            None => [(rx.0, ry.0), (rx.1, ry.0), (rx.0, ry.1), (rx.1, ry.1)]
                .into_iter()
                .all(|(px, py)| dist2d_seg(px, py, m.from.x, m.from.y, m.to.x, m.to.y) <= r),
        }
    };
    let mut best: Option<Span> = None;
    for &(dx, dy) in offsets {
        let (mut h, mut z) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
        for (px, py) in [(x.0 + dx, y.0 + dy), (x.1 + dx, y.0 + dy), (x.0 + dx, y.1 + dy), (x.1 + dx, y.1 + dy)] {
            let q = cut.frame.back(Point3::new(px, py, 0.0));
            let qh = if w_ax == 0 { q.y } else { q.x };
            h = (h.0.min(qh), h.1.max(qh));
            z = (z.0.min(q.z), z.1.max(q.z));
        }
        if !(h.0.is_finite() && h.1.is_finite() && z.0 > z_cut) {
            continue;
        }
        // Each convex part's chord on the region's two extreme lines; the
        // rectangle test settles the ring, which is not convex.
        let lines = [at(0.0, h.0, z.0), at(0.0, h.1, z.0)];
        let mut found: Vec<Span> = Vec::new();
        match &arc {
            Some(a) => {
                if !a.between(z.1) {
                    continue;
                }
                for c in [a.sweep.from, a.sweep.to] {
                    if let (Some(p), Some(q)) = (a.disc(c, lines[0], dw), a.disc(c, lines[1], dw)) {
                        found.push((p.0.max(q.0), p.1.min(q.1)));
                    }
                }
                found.extend(shared(&a.ring(lines[0], dw), &a.ring(lines[1], dw)));
            }
            None => {
                if let (Some(p), Some(q)) = (capsule(m.from, m.to, lines[0], dw, r), capsule(m.from, m.to, lines[1], dw, r)) {
                    found.push((p.0.max(q.0), p.1.min(q.1)));
                }
            }
        }
        found.retain(|&w| w.1 > w.0 && holds(w, h));
        for w in merged(found) {
            if best.is_none_or(|b| w.1 - w.0 > b.1 - b.0) {
                best = Some(w);
            }
        }
    }
    let (w0, w1) = best?;
    let pt = |w: f64| at(w, 0.0, 0.0);
    let (za, zb) = (cut.frame.apply(pt(w0)).z, cut.frame.apply(pt(w1)).z);
    Some((za.min(zb), za.max(zb)))
}

/// A necessary test before any chord: some stencil offset must put the
/// region inside the section's band across the ray (the path's box
/// widened by the tool radius) and above the floor (below the flank top
/// for an arc). An offset moves the region at most its own length, in
/// the cut's frame as in the world. Most cuts beside a region fail it,
/// so the chords and rectangle tests run only where they can succeed.
fn reachable(cut: &Cut, w_ax: usize, arc: Option<&LevelFlatArc>, x: Span, y: Span, offsets: &[(f64, f64)]) -> bool {
    let m = &cut.profile.motion;
    let r = cut.profile.radius;
    let reach = offsets.iter().fold(0.0f64, |a, &(dx, dy)| a.max(dx.hypot(dy))) + 1e-9;
    let (mut h, mut z) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
    for (px, py) in [(x.0, y.0), (x.1, y.0), (x.0, y.1), (x.1, y.1)] {
        let q = cut.frame.back(Point3::new(px, py, 0.0));
        let qh = if w_ax == 0 { q.y } else { q.x };
        h = (h.0.min(qh), h.1.max(qh));
        z = (z.0.min(q.z), z.1.max(q.z));
    }
    let band = match arc {
        Some(a) => {
            let (x0, x1, y0, y1) = a.sweep.bbox();
            if w_ax == 0 { (y0 - r, y1 + r) } else { (x0 - r, x1 + r) }
        }
        None if w_ax == 0 => (m.from.y.min(m.to.y) - r, m.from.y.max(m.to.y) + r),
        None => (m.from.x.min(m.to.x) - r, m.from.x.max(m.to.x) + r),
    };
    let top = arc.map_or(f64::INFINITY, |a| a.floor + a.flank);
    h.0 + reach >= band.0 && h.1 - reach <= band.1 && z.0 + reach > m.from.z && z.1 - reach < top
}

/// Where the region `x` x `y` crosses the end of a side-on level path
/// (the world line two cuts' sections meet on, or a floor's plane): the
/// split nearest the region's middle, `(true, x)` or `(false, y)`. Each
/// cut's section proves only its own side of such a line, so a region
/// across it is read as its two halves. Only cuts that reach the region
/// count: an end far off splits nothing.
pub(super) fn side_junction(h: &History, x: (f64, f64), y: (f64, f64)) -> Option<(bool, f64)> {
    let (cx, cy) = ((x.0 + x.1) * 0.5, (y.0 + y.1) * 0.5);
    let (sx, sy) = ((x.1 - x.0).max(f64::MIN_POSITIVE), (y.1 - y.0).max(f64::MIN_POSITIVE));
    let mut best: Option<(f64, bool, f64)> = None;
    for cut in &h.cuts {
        if cut.frame.q[2][2] != 0.0 || ray_axis(cut).is_none() {
            continue;
        }
        let (lo, hi) = cut_current_bounds(cut);
        if hi.x < x.0 || lo.x > x.1 || hi.y < y.0 || lo.y > y.1 {
            continue;
        }
        let m = &cut.profile.motion;
        for e in [m.from, m.to] {
            let p = cut.frame.apply(e);
            for (along_x, c, lo, hi, mid, size) in [(true, p.x, x.0, x.1, cx, sx), (false, p.y, y.0, y.1, cy, sy)] {
                if c > lo && c < hi {
                    let off = (c - mid).abs() / size;
                    if best.is_none_or(|b| off < b.0) {
                        best = Some((off, along_x, c));
                    }
                }
            }
        }
    }
    best.map(|(_, along_x, c)| (along_x, c))
}
