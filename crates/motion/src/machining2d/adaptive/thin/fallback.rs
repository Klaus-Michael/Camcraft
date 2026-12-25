//! Fallback engagement-front sweeping, half-moon support-cap reservation,
//! rounded wall-cleanup laps, piece committing/chaining, and air lead-ins.
//!
//! Provenance: clean-room engagement-front geometry (`loops`, `wall`, `air_chain`)
//! plus our half-moon cap fallback ported from our earlier open-source prototype.
//! No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;
use crate::machining2d::slots::chord_clears;

use super::super::air_chain::{chord, grow_marks, link, split_runs};
use super::super::air_uncross::Kept;
use super::super::front::{densify, dist, len};
use super::super::raster::Raster;
use super::super::{first_crossing, loops, wall};
use super::features::support_cap;
use super::join::{note_worst, pass_cut_scales, pass_normal};
use super::stage0::{MIN_REM_CELLS, State};

/// Stepover ladder (fractions of optimal width) for fallback fronts / corner easing.
const THIN_STEPS: [f64; 7] = [1.0, 0.85, 0.70, 0.55, 0.40, 0.25, 0.14];

impl State<'_> {
    /// Commit one pre-validated polyline `piece` onto `ras`, `rem_mat`, `kept`,
    /// and `passes`, optionally chaining in-plane onto `passes.last()` via a
    /// clear direct chord or `air_chain::link` retrace (0 hops, same stretch).
    pub(super) fn commit_piece(
        &mut self,
        piece: Vec<Point2>,
        scales: (f64, f64),
        chain_prev: bool,
        allow_retrace: bool,
    ) -> Result<bool, GenError> {
        if piece.len() < 2 {
            return Ok(false);
        }
        let d = 2.0 * self.s.r;
        let link_lim = (self.bound - 1.0).max(self.bite);
        if chain_prev
            && let Some(last) = self.passes.last()
            && let Some(&last_end) = last.last()
        {
            let joint_opt: Option<Vec<Point2>> = if dist(last_end, piece[0]) <= 1e-4 {
                Some(Vec::new())
            } else if dist(last_end, piece[0]) <= 5.0 * d
                && let Some(ch) = chord(&self.ras, &self.kept, self.center, last_end, piece[0], (self.s.r, self.rim, link_lim))
            {
                let n = ch.len();
                Some(ch.into_iter().skip(1).take(n.saturating_sub(2)).collect())
            } else if allow_retrace
                && let Some(t) = self.tail
                && let Some(prev_run) = last.get(t..)
            {
                link(&self.ras, &self.kept, self.center, prev_run, piece[0], (self.s.r, self.rim, link_lim))
            } else {
                None
            };

            if let Some(joint) = joint_opt {
                let mut bridge = Vec::with_capacity(joint.len() + 2);
                bridge.push(last_end);
                bridge.extend_from_slice(&joint);
                bridge.push(piece[0]);
                let mut combined = bridge.clone();
                combined.extend_from_slice(&piece[1..]);
                if !self.kept.crosses_any(&bridge)
                    && !self.kept.crosses_any(&piece)
                    && first_crossing(std::slice::from_ref(&combined)).is_none()
                {
                    if self.tick_work(self.cell_weight) {
                        return Ok(false);
                    }
                    let mut b_trial = self.ras.clone();
                    let before = b_trial.standing();
                    let bwk = b_trial.walk_until(&combined, self.read, self.bound + 1e-9);
                    if bwk.0 <= self.bound + 1e-9 && before.saturating_sub(b_trial.standing()) >= 2 {
                        note_worst(&mut self.worst, bwk);
                        self.ras = b_trial;
                        self.kept.add(&bridge);
                        self.kept.add(&piece);
                        self.erase_sweep(&piece)?;
                        if let Some(last_mut) = self.passes.last_mut() {
                            let run_start = last_mut.len() + joint.len();
                            last_mut.extend(joint);
                            last_mut.extend(piece);
                            self.tail = Some(run_start);
                        }
                        if let Some(last_sc) = self.pass_scales.last_mut() {
                            last_sc.0 = last_sc.0.min(scales.0);
                            last_sc.1 = last_sc.1.min(scales.1);
                        }
                        return Ok(true);
                    }
                }
            }
        }

        if self.kept.crosses_any(&piece) || first_crossing(std::slice::from_ref(&piece)).is_some() {
            return Ok(false);
        }
        if self.tick_work(self.cell_weight) {
            return Ok(false);
        }
        let mut p_trial = self.ras.clone();
        let before = p_trial.standing();
        let pwk = p_trial.walk_until(&piece, self.read, self.bound + 1e-9);
        if pwk.0 > self.bound + 1e-9 || before.saturating_sub(p_trial.standing()) < 2 {
            return Ok(false);
        }
        note_worst(&mut self.worst, pwk);
        self.ras = p_trial;
        self.erase_sweep(&piece)?;
        self.kept.add(&piece);
        self.passes.push(piece);
        self.pass_scales.push(scales);
        self.tail = Some(0);
        Ok(true)
    }

    /// Fallback constant-engagement front pass (`loops::cleared_loops` on
    /// `active ∪ part`) for any irregular cusp or residual pocket not covered
    /// by conformal offsets or trochoid channels.
    pub(super) fn step_fallback_front(&mut self, domain: &Region, start_rung: &mut usize) -> Result<bool, GenError> {
        if self.tick_work(self.poly_weight * 8) {
            return Ok(false);
        }
        let active = self.active_mat()?;
        if active.area() < MIN_REM_CELLS * self.ras.h * self.ras.h {
            return Ok(false);
        }
        let solid = active.union(self.part)?;
        let d = 2.0 * self.s.r;
        let r0 = (*start_rung).saturating_sub(1);
        for (ri, &f) in THIN_STEPS.iter().enumerate().skip(r0) {
            if self.tick_work(self.poly_weight * 25) {
                return Ok(false);
            }
            let e = (self.s.r - d * self.s.load * f).max(0.02 * self.s.r);
            let loop_smooth = if ri >= 3 { self.s.smooth.min(0.20 * self.s.r) } else { self.s.smooth.min(0.35 * self.s.r) };
            let room = loops::cleared_loops(
                &solid,
                e,
                domain,
                (self.s.climb, self.seg, loop_smooth),
                (&self.ras, self.rim, 0.5 * self.bound, self.bite),
            )?;
            let mut segs: Vec<Vec<Point2>> = Vec::new();
            for l in room.iter().filter(|l| l.front > 2.0 * self.ras.h) {
                for seg_pts in l.segments(0.0, 2.0 * self.s.smooth) {
                    if seg_pts.len() >= 2 {
                        segs.push(seg_pts);
                    }
                }
            }
            if segs.is_empty() {
                continue;
            }
            segs.sort_by(|a, b| len(b).total_cmp(&len(a)));
            let last_rung = ri + 1 == THIN_STEPS.len();
            for seg_pts in &segs {
                let sc = pass_cut_scales(seg_pts, &self.thin_feats, self.height_mm, d, &self.policy);
                for raw in self.kept.split(seg_pts) {
                    if raw.len() < 2 {
                        continue;
                    }
                    let prep = if self.ras.disc_clear(raw[0], self.s.r) {
                        raw
                    } else if let Some(led) =
                        lead_from_air(&raw, &self.ras, &self.kept, self.center, self.s.r, self.w * f, self.rim, self.bound, self.s.climb)
                    {
                        led
                    } else {
                        continue;
                    };
                    let mut trial = self.ras.clone();
                    let wk = trial.walk_until(&prep, self.read, self.bound + 1e-9);
                    let cand = if wk.0 <= self.bound + 1e-9 {
                        Some((prep, trial))
                    } else {
                        let mut pt = self.ras.clone();
                        let (pref, _) = safe_prefix(&prep, &mut pt, self.read, self.bound + 1e-9);
                        (pref.len() >= 2 && self.ras.standing().saturating_sub(pt.standing()) >= 4).then_some((pref, pt))
                    };
                    if let Some((piece, next_ras)) = cand {
                        if self.thr > self.ras.h {
                            if self.tick_work(self.poly_weight * 12) {
                                return Ok(false);
                            }
                            let (_, next_pcs) = self.wall_map.describe_raster(&next_ras);
                            if let Some(bad) = next_pcs.iter().find(|p| {
                                !p.backed && p.thin && p.wrap_deg > self.policy.wrap_trigger_deg && p.attachment_mm < 2.0 * self.thr
                            }) {
                                if !last_rung {
                                    continue;
                                }
                                let cap_r = self.s.r.max(2.0 * self.thr);
                                if let Some(cap) = support_cap(&active, self.part, bad.centroid, cap_r, 0.05)? {
                                    self.reserved_caps.push(cap);
                                    self.half_moons += 1;
                                    return Ok(true);
                                }
                            }
                        }
                        if self.commit_piece(piece, sc, true, true)? {
                            *start_rung = ri;
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    /// Rounded wall-cleanup laps on `domain` (`0.5*r -> 0.25*r -> 0.0`) where any
    /// wall cusp remains, chained in-plane when possible.
    pub(super) fn run_wall_laps(&mut self, domain: &Region) -> Result<(), GenError> {
        if self.rem_mat.area() <= 2.0 * self.ras.h * self.ras.h {
            return Ok(());
        }
        let r = self.s.r;
        let d = 2.0 * r;
        for &rf in &[0.5, 0.25, 0.10, 0.0] {
            let (laps, _) = wall::laps(domain, self.s.climb, rf * r, self.seg);
            for lap in laps {
                let bites: Vec<bool> = lap.iter().map(|&p| !self.ras.disc_clear(p, r)).collect();
                if !bites.iter().any(|&b| b) {
                    continue;
                }
                let grown = grow_marks(&bites);
                for run in split_runs(&lap, &grown) {
                    if run.len() < 2 {
                        continue;
                    }
                    let sc = pass_cut_scales(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                    for piece in self.kept.split(&run) {
                        if piece.len() < 2 {
                            continue;
                        }
                        if self.tick_work(self.poly_weight.max(self.cell_weight) * 2) {
                            return Ok(());
                        }
                        let mut trial = self.ras.clone();
                        let wk = trial.walk_until(&piece, self.read, self.bound + 1e-9);
                        if wk.0 <= self.bound + 1e-9 {
                            let _ = self.commit_piece(piece, sc, true, true)?;
                        } else {
                            let mut pt = self.ras.clone();
                            let (pref, _) = safe_prefix(&piece, &mut pt, self.read, self.bound + 1e-9);
                            if pref.len() >= 2 {
                                let _ = self.commit_piece(pref, sc, true, true)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Prepend a short clear lead-in from nearby open air onto `run[0]` when `run[0]`
/// touches stock, preferring tangent-back `-t` then cleared-side oblique ramp.
#[allow(clippy::too_many_arguments)]
pub(super) fn lead_from_air(
    run: &[Point2],
    ras: &Raster,
    kept: &Kept,
    center: &Region,
    r: f64,
    w: f64,
    rim: f64,
    bound: f64,
    climb: bool,
) -> Option<Vec<Point2>> {
    if run.len() < 2 {
        return None;
    }
    let p0 = run[0];
    let n0 = pass_normal(run, 0, climb);
    let l0 = dist(run[0], run[1]).max(1e-9);
    let t0 = Point2::new((run[1].x - run[0].x) / l0, (run[1].y - run[0].y) / l0);
    let step = (0.25 * w).clamp(0.10, 0.35 * r);
    for k in 1..=12 {
        let g = 0.25 * k as f64 * w;
        let q = Point2::new(p0.x - t0.x * g, p0.y - t0.y * g);
        if center.contains(q) && chord_clears(center, q, p0) && ras.disc_clear(q, r) {
            let lead = densify(&[q, p0], step, false);
            if !kept.crosses_any(&lead) && ras.peek(&lead, rim, 0.1 * r) <= bound + 1e-9 {
                let mut out = lead;
                out.extend_from_slice(&run[1..]);
                return Some(out);
            }
        }
    }
    let dense = densify(run, step, false);
    for k in 1..=12 {
        let mut g = 0.25 * k as f64 * w;
        let first = Point2::new(p0.x + n0.x * g, p0.y + n0.y * g);
        if !(center.contains(first) && ras.disc_clear(first, r)) {
            continue;
        }
        let mut stock = ras.clone();
        let mut pass = vec![first];
        stock.cut(first, first, r);
        let mut i = 1usize;
        let mut ok = true;
        let lim = (bound - 1.0).max(0.5 * bound);
        while i < dense.len() && g > 1e-6 {
            let Some(&prev) = pass.last() else { break };
            let ds = dist(dense[i - 1], dense[i]);
            let ni = pass_normal(&dense, i, climb);
            let mut best: Option<(f64, f64, Point2)> = None;
            for sk in 0..=10 {
                let gj = (g + ds * (0.1 - 1.1 * sk as f64 / 10.0)).max(0.0);
                let q = if gj > 1e-6 { Point2::new(dense[i].x + ni.x * gj, dense[i].y + ni.y * gj) } else { dense[i] };
                if !(center.contains(q) && chord_clears(center, prev, q)) || kept.crosses_any(&[prev, q]) {
                    continue;
                }
                let deg = stock.peek(&[prev, q], rim, 0.1 * r);
                let fits = deg <= lim;
                if best.is_none_or(|(bd, bg, _)| (fits && (gj < bg || bd > lim)) || (!fits && bd > lim && deg < bd)) {
                    best = Some((deg, gj, q));
                }
            }
            let Some((bd, gj, q)) = best else {
                ok = false;
                break;
            };
            if bd > bound + 1e-9 {
                ok = false;
                break;
            }
            stock.cut(prev, q, r);
            pass.push(q);
            g = gj;
            i += 1;
        }
        if ok && pass.len() >= 2 {
            if g <= 1e-6 && i < dense.len() {
                pass.extend_from_slice(&dense[i..]);
            }
            if !kept.crosses_any(&pass) && first_crossing(std::slice::from_ref(&pass)).is_none() {
                return Some(pass);
            }
        }
    }
    None
}

/// Drop the first `skip_dist` mm of arc length from `pts` (leaving at least 2 points).
pub(super) fn trim_front_prefix(pts: &[Point2], skip_dist: f64) -> Option<Vec<Point2>> {
    if pts.len() < 2 {
        return None;
    }
    let mut acc = 0.0;
    for i in 1..pts.len() {
        let seg_l = dist(pts[i - 1], pts[i]);
        if acc + seg_l >= skip_dist {
            let t = ((skip_dist - acc) / seg_l.max(1e-12)).clamp(0.0, 1.0);
            let p_start = Point2::new(pts[i - 1].x + (pts[i].x - pts[i - 1].x) * t, pts[i - 1].y + (pts[i].y - pts[i - 1].y) * t);
            let mut out = Vec::with_capacity(pts.len() - i + 1);
            out.push(p_start);
            if dist(p_start, pts[i]) > 1e-6 {
                out.push(pts[i]);
            }
            out.extend_from_slice(&pts[i + 1..]);
            return (out.len() >= 2 && len(&out) > 1e-3).then_some(out);
        }
        acc += seg_l;
    }
    None
}

/// Walk `pts` segment by segment on `ras` in place, stopping right before the
/// first segment whose contact angle exceeds `limit`. Safe on empty `pts`.
pub(super) fn safe_prefix(
    pts: &[Point2],
    ras: &mut Raster,
    (r, rim, step): (f64, f64, f64),
    limit: f64,
) -> (Vec<Point2>, (f64, Point2)) {
    let Some(&p0) = pts.first() else {
        return (Vec::new(), (0.0, Point2::new(0.0, 0.0)));
    };
    let mut out = vec![p0];
    let mut worst = (0.0f64, p0);
    for w in pts.windows(2) {
        let deg = ras.peek(w, rim, step);
        if deg > limit {
            break;
        }
        note_worst(&mut worst, (deg, w[1]));
        ras.cut(w[0], w[1], r);
        out.push(w[1]);
    }
    (out, worst)
}
