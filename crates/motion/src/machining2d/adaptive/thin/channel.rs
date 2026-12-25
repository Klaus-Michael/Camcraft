//! Open concave bay detection, mouth orientation, and bi-directional
//! non-crossing trochoidal corridor/channel clearing.
//!
//! Provenance: clean-room trochoidal milling geometry (Otkur & Lazoglu 2007;
//! CamCraft's `trochoid::front_arcs`). No vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::machining2d::pocket_hsm::components;
use crate::machining2d::slots::chord_clears;

use super::super::front::{dist, len};
use super::super::medial::Spine;
use super::super::raster::Raster;
use super::super::{SPIRAL_STEPS, first_crossing, trochoid};
use super::join::note_worst;
use super::ring_ops::clip_polyline_s_ge;
use super::stage0::State;

impl State<'_> {
    /// Clear a narrow open-ended channel or punch a centerline entry corridor
    /// into a wide open bay using CamCraft's non-crossing trochoidal front arcs
    /// marching monotonically from the open mouth along `n_in`.
    pub(super) fn clear_channel_trochoid(
        &mut self,
        piece: &Region,
        n_in: Point2,
        mouth_pt: Point2,
        mouth_w: f64,
        max_rho: Option<f64>,
        scales: (f64, f64),
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let t_perp = Point2::new(-n_in.y, n_in.x);
        let u_mid = mouth_pt.x * t_perp.x + mouth_pt.y * t_perp.y;
        let (mut s_min, mut s_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for l in piece.loops() {
            for &p in l.points() {
                let s = p.x * n_in.x + p.y * n_in.y;
                s_min = s_min.min(s);
                s_max = s_max.max(s);
            }
        }
        if !(s_min.is_finite() && s_max.is_finite() && s_max - s_min > 0.5 * r) {
            return Ok(0);
        }
        let pt = |s: f64, u: f64| Point2::new(s * n_in.x + u * t_perp.x, s * n_in.y + u * t_perp.y);

        let s_probe = (s_min + 0.5 * (s_max - s_min).min(d)).min(s_max - 0.5 * r).max(s_min);
        let probe_c = pt(s_probe, u_mid);
        if !self.center.contains(probe_c) {
            return Ok(0);
        }
        let mut half_pos = 0.0f64;
        let mut half_neg = 0.0f64;
        let step_u = (0.02 * r).clamp(0.015, 0.05);
        let u_cap = mouth_w.max(2.0 * d);
        while half_pos + step_u <= u_cap && self.center.contains(pt(s_probe, u_mid + half_pos + step_u)) {
            half_pos += step_u;
        }
        while half_neg + step_u <= u_cap && self.center.contains(pt(s_probe, u_mid - half_neg - step_u)) {
            half_neg += step_u;
        }
        let u_c = u_mid + 0.5 * (half_pos - half_neg);
        let half_w = 0.5 * (half_pos + half_neg);
        let rho = match max_rho {
            Some(cap) => (half_w - 0.04 * r).min(cap),
            None => (half_w - 0.008).min(1.25 * r),
        };
        if rho < 0.20 * r {
            return Ok(0);
        }

        let mut s_end = s_min;
        let mut s_cur = s_min - r;
        let s_limit = s_max + 0.5 * r;
        let probe_step = (0.20 * r).max(0.15);
        let fits_at = |sc: f64| {
            [0.0, rho, -rho].iter().all(|&du| self.center.contains(pt(sc, u_c + du)))
                && self.center.contains(pt(sc + rho, u_c))
        };
        while s_cur <= s_limit {
            if fits_at(s_cur) {
                s_end = s_cur;
            } else if s_cur > s_min + 0.5 * r {
                break;
            }
            s_cur += probe_step;
        }
        while s_end + 0.04 <= s_limit && fits_at(s_end + 0.04) {
            s_end += 0.04;
        }
        while s_end + 0.005 <= s_limit && fits_at(s_end + 0.005) {
            s_end += 0.005;
        }

        // Require a real corridor advance (>= 0.75 * D into the bay) so shallow
        // tapered/triangular notches skip broken trochoid arcs and clear cleanly
        // in one continuous Stage 2.5 conformal zig-zag pass.
        if s_end - s_min < 0.75 * d {
            return Ok(0);
        }

        let s_clip_min = s_min - r + 0.02;
        let s_start = (s_min - r - rho - 0.05).min(s_end - self.w);
        if s_end - s_start < 0.5 * self.w {
            return Ok(0);
        }

        let spine = Spine::Open(vec![pt(s_start, u_c), pt(s_end, u_c)]);
        let ladder: Vec<f64> = SPIRAL_STEPS.iter().map(|&f| d * self.s.load * f).collect();
        let sag = (0.008 * r).clamp(0.004, 0.03);
        let mut chosen_arcs: Option<Vec<Vec<Point2>>> = None;
        for &step_s in &ladder {
            let Some(raw_arcs) = trochoid::front_arcs(&spine, rho, step_s, self.s.climb, sag) else {
                continue;
            };
            let mut valid_arcs: Vec<Vec<Point2>> = Vec::with_capacity(raw_arcs.len());
            for (ai, a) in raw_arcs.into_iter().enumerate() {
                let s_cut = s_clip_min + (ai as f64) * 0.002;
                let clipped = clip_polyline_s_ge(&a, n_in, s_cut);
                let mut cur: Vec<Point2> = Vec::new();
                let mut flush_cur = |c: &mut Vec<Point2>| {
                    if c.len() >= 2 {
                        for piece in self.kept.split(c) {
                            if piece.len() >= 2 && len(&piece) >= 0.04 * rho {
                                valid_arcs.push(piece);
                            }
                        }
                    }
                    c.clear();
                };
                for p in clipped {
                    if self.center.contains(p) {
                        cur.push(p);
                    } else {
                        flush_cur(&mut cur);
                    }
                }
                flush_cur(&mut cur);
            }
            if valid_arcs.is_empty() {
                continue;
            }
            let mut trial = self.ras.clone();
            let head = &valid_arcs[..valid_arcs.len().min(32)];
            let wk = trochoid::walk_arcs(&mut trial, head, self.read);
            if wk.0 <= self.bound + 1e-9 {
                chosen_arcs = Some(valid_arcs);
                break;
            }
        }
        let Some(arcs) = chosen_arcs else {
            return Ok(0);
        };
        if arcs.len() > 1400 {
            return Ok(0);
        }

        let mut committed = 0usize;
        let mut chain: Vec<Point2> = Vec::new();
        let mut flip = false;
        // Full-path crossing verification before committing the joined chain.
        let flush_chain = |st: &mut State<'_>, ch: &mut Vec<Point2>| -> Result<usize, GenError> {
            if ch.len() < 2 {
                ch.clear();
                return Ok(0);
            }
            let path = std::mem::take(ch);
            let mut n = 0usize;
            for piece in st.kept.split(&path) {
                if piece.len() >= 2 && first_crossing(std::slice::from_ref(&piece)).is_none() {
                    st.erase_sweep(&piece)?;
                    st.kept.add(&piece);
                    st.passes.push(piece);
                    st.pass_scales.push(scales);
                    st.tail = Some(0);
                    n += 1;
                }
            }
            Ok(n)
        };

        for (ai, raw_arc) in arcs.into_iter().enumerate() {
            if ai % 4 == 0 && self.tick_work(self.poly_weight.max(self.cell_weight)) {
                break;
            }
            let mut oriented = raw_arc;
            if flip {
                oriented.reverse();
            }
            if let Some(&prev_end) = chain.last() {
                let conn_len = dist(prev_end, oriented[0]);
                let mut walk_seg = Vec::with_capacity(oriented.len() + 1);
                walk_seg.push(prev_end);
                walk_seg.extend_from_slice(&oriented);
                let conn_ok = conn_len <= 1.2 * self.w.max(0.5)
                    && chord_clears(self.center, prev_end, oriented[0])
                    && !self.kept.crosses_any(&walk_seg);
                if conn_ok {
                    let mut trial = self.ras.clone();
                    let before = trial.standing();
                    let wk = trial.walk_until(&walk_seg, self.read, self.bound + 1e-9);
                    if wk.0 <= self.bound + 1e-9 && before.saturating_sub(trial.standing()) >= 1 {
                        let tail_start = chain.len().saturating_sub(256);
                        let mut chk = chain[tail_start..].to_vec();
                        chk.extend_from_slice(&oriented);
                        if first_crossing(std::slice::from_ref(&chk)).is_none() {
                            note_worst(&mut self.worst, wk);
                            self.ras = trial;
                            if dist(prev_end, oriented[0]) <= 1e-6 {
                                chain.extend_from_slice(&oriented[1..]);
                            } else {
                                chain.extend(oriented);
                            }
                            flip = !flip;
                            continue;
                        }
                    }
                }
                committed += flush_chain(self, &mut chain)?;
                if flip {
                    oriented.reverse();
                }
                flip = false;
            }
            if self.kept.crosses_any(&oriented) || first_crossing(std::slice::from_ref(&oriented)).is_some() {
                continue;
            }
            let mut trial = self.ras.clone();
            let before = trial.standing();
            let wk = trial.walk_until(&oriented, self.read, self.bound + 1e-9);
            if wk.0 > self.bound + 1e-9 || before.saturating_sub(trial.standing()) < 2 {
                continue;
            }
            note_worst(&mut self.worst, wk);
            self.ras = trial;
            chain = oriented;
            flip = true;
        }
        committed += flush_chain(self, &mut chain)?;
        Ok(committed)
    }
}

/// Detect true open concave bays/channels: components of `(hull(part) - part) ∩ mat`
/// touching outside the hull along an open mouth and enclosed by `part` along >= 60%
/// of their perimeter (strictly above the `2 / (2 + sqrt(2)) ≈ 58.6%` supremum of an
/// open 90-degree exterior L-step/peninsula).
pub(super) fn detect_open_bays(part: &Region, mat: &Region, stock: &Region, r: f64) -> Result<Vec<Region>, GenError> {
    if part.is_empty() || mat.is_empty() {
        return Ok(Vec::new());
    }
    let pts: Vec<Point2> = part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
    let Some(hull_loop) = Loop::convex_hull(&pts)? else {
        return Ok(Vec::new());
    };
    let hull = Region::new(vec![hull_loop])?;
    let bays = hull.difference(part)?.intersect(mat)?;
    if bays.is_empty() {
        return Ok(Vec::new());
    }
    let outside_hull = stock.offset(r)?.difference(&hull)?;
    let part_band = part.offset(0.15)?;
    let mut out = Vec::new();
    for bay in components(&bays)? {
        if bay.area() < r * r * 0.25 {
            continue;
        }
        if bay.offset(0.1)?.intersect(&outside_hull)?.is_empty() {
            continue;
        }
        let (mut wall_len, mut tot_len) = (0.0f64, 0.0f64);
        for l in bay.loops() {
            let lp = l.points();
            for i in 0..lp.len() {
                let (a, b) = (lp[i], lp[(i + 1) % lp.len()]);
                let el = dist(a, b);
                tot_len += el;
                let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
                if part_band.contains(mid) {
                    wall_len += el;
                }
            }
        }
        if tot_len > 1e-6 && wall_len / tot_len >= 0.60 {
            out.push(bay);
        }
    }
    Ok(out)
}

/// Find the widest open mouth of `piece` facing already-cleared space or air
/// whose inward probe enters `center`. Returns `(inward_normal, mouth_center, mouth_width, perp_span)`.
pub(super) fn find_open_mouth(
    piece: &Region,
    part: &Region,
    center: &Region,
    ras: &Raster,
    r: f64,
    diag: f64,
) -> Option<(Point2, Point2, f64, f64)> {
    let (lo, hi) = piece.bounds()?;
    let pc = Point2::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
    let mut best: Option<(f64, Point2, Point2)> = None;
    let probe_eps = (2.0 * ras.h).max(0.15);

    for l in piece.loops() {
        let pts = l.points();
        let n = pts.len();
        if n < 3 {
            continue;
        }
        let mut bins = [(0.0f64, Point2::new(0.0, 0.0), Point2::new(0.0, 0.0), 0.0f64); 8];
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let el = dist(a, b);
            if el < 1e-6 {
                continue;
            }
            let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
            let (tx, ty) = ((b.x - a.x) / el, (b.y - a.y) / el);
            let out_n = if l.area() > 0.0 { Point2::new(ty, -tx) } else { Point2::new(-ty, tx) };
            let outside_pt = Point2::new(mid.x + out_n.x * probe_eps, mid.y + out_n.y * probe_eps);
            if !part.contains(outside_pt) && !ras.mat(outside_pt) {
                let in_n = Point2::new(-out_n.x, -out_n.y);
                let ang = in_n.y.atan2(in_n.x).rem_euclid(std::f64::consts::TAU);
                let bi = ((ang / std::f64::consts::FRAC_PI_4).round() as usize) % 8;
                bins[bi].0 += el;
                bins[bi].1.x += mid.x * el;
                bins[bi].1.y += mid.y * el;
                bins[bi].2.x += in_n.x * el;
                bins[bi].2.y += in_n.y * el;
                bins[bi].3 += el;
            }
        }
        for (tot, mp, np, wsum) in bins {
            if wsum <= 0.5 * r {
                continue;
            }
            let nl = np.x.hypot(np.y).max(1e-9);
            let in_n = Point2::new(np.x / nl, np.y / nl);
            let mpt = Point2::new(mp.x / wsum, mp.y / wsum);
            let probe_in = Point2::new(mpt.x + in_n.x * r, mpt.y + in_n.y * r);
            if !center.contains(probe_in) {
                continue;
            }
            let to_c = Point2::new(pc.x - mpt.x, pc.y - mpt.y);
            let align = (to_c.x * in_n.x + to_c.y * in_n.y) / diag;
            let score = tot + 0.1 * align.max(0.0);
            if best.is_none_or(|(bs, _, _)| score > bs) {
                best = Some((score, in_n, mpt));
            }
        }
    }

    let (mouth_w, in_n, mpt) = best?;
    let t_perp = Point2::new(-in_n.y, in_n.x);
    let (mut pmin, mut pmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in piece.loops() {
        for &p in l.points() {
            let proj = p.x * t_perp.x + p.y * t_perp.y;
            pmin = pmin.min(proj);
            pmax = pmax.max(proj);
        }
    }
    Some((in_n, mpt, mouth_w, (pmax - pmin).max(0.0)))
}
