//! Conformal wall-offset roughing (`part.offset(r + d_k)`) and closed-spiral
//! ramping for balanced, wall-backed thinning of ribs, islands, and webs.
//!
//! Provenance: clean-room 2D offset contours (Held 1991) and continuous spiral
//! ramping (Held & Spielberger 2009). No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;

use super::super::air_chain::split_runs;
use super::super::first_crossing;
use super::super::front::{densify, dist, len};
use super::super::raster::Raster;
use super::fallback::{lead_from_air, safe_prefix, trim_front_prefix};
use super::join::{nearest_idx, note_worst, pass_cut_scales};
use super::ring_ops::{conformal_ring, flush_closed_spiral, grow_inside, is_convex_region, ramp_onto};
use super::stage0::{AIR_GAP, State};

impl State<'_> {
    /// Conformal wall-offset roughing (`target_part.offset(r + d_k)`) inside
    /// `domain` from outermost uncut distance `d_max` down to `stop_dist`.
    pub(super) fn run_conformal_offsets(
        &mut self,
        target_part: &Region,
        domain: &Region,
        stop_dist: f64,
        step_scale: f64,
        allow_closed_spiral: bool,
        morph_hull: bool,
    ) -> Result<usize, GenError> {
        self.run_conformal_offsets_from(target_part, domain, stop_dist, step_scale, allow_closed_spiral, morph_hull, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_conformal_offsets_from(
        &mut self,
        target_part: &Region,
        domain: &Region,
        stop_dist: f64,
        step_scale: f64,
        allow_closed_spiral: bool,
        morph_hull: bool,
        start_d_hint: Option<f64>,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let w_nom = (self.w * step_scale).max(0.25 * self.w);

        let Some((lo, hi)) = self.rem_mat.bounds() else {
            return Ok(0);
        };
        let max_probe = dist(lo, hi) + r;
        let mut d_max = 0.0f64;
        let probe_step = (0.75 * w_nom).max(0.3);
        let mut probe_d = stop_dist;
        while probe_d <= max_probe {
            if self.tick_work(self.poly_weight) {
                return Ok(0);
            }
            let off = target_part.offset(r + probe_d)?;
            let mut touches = false;
            for l in off.loops() {
                let ring = densify(l.points(), self.seg.max(0.5), true);
                if ring.iter().any(|&p| domain.contains(p) && !self.ras.disc_clear(p, r)) {
                    touches = true;
                    break;
                }
            }
            if touches {
                d_max = probe_d;
            } else if probe_d > d_max + 2.0 * r {
                break;
            }
            probe_d += probe_step;
        }
        if d_max <= stop_dist + 1e-4 {
            return Ok(0);
        }

        let span = d_max - stop_dist;
        let n_steps = (span / w_nom).ceil().max(1.0) as usize;
        let step_w = span / n_steps as f64;

        let mut committed = 0usize;
        let mut spiral: Vec<Point2> = Vec::new();
        let mut last_closed_ring: Option<Vec<Point2>> = None;
        let mut spiral_sc = (1.0f64, 1.0f64);
        let mut prev_run_mid: Option<Point2> = None;
        let part_is_convex = is_convex_region(target_part);

        let make_off = |dk: f64| -> Result<Region, GenError> {
            if part_is_convex {
                Ok(target_part.offset(r + dk)?)
            } else {
                let fillet_r = if morph_hull {
                    (2.2 * dk).clamp(0.42 * r, 10.0)
                } else if allow_closed_spiral {
                    (0.5 * r).min(0.20 * r + 0.5 * dk)
                } else {
                    (0.5 * r).min(0.5 * dk)
                };
                if fillet_r <= 0.02 {
                    Ok(target_part.offset(r + dk)?)
                } else {
                    let off_smooth = target_part.offset(r + dk + fillet_r)?.offset(-fillet_r)?;
                    if off_smooth.is_empty() { Ok(target_part.offset(r + dk)?) } else { Ok(off_smooth) }
                }
            }
        };

        let mut cur_d = match start_d_hint {
            Some(sd) if sd > stop_dist + 1e-4 => sd + step_w,
            _ => d_max + step_w,
        };
        let target_d = stop_dist.max(0.008);
        for _iter in 0..(n_steps * 6 + 16) {
            crate::cancel::check_inner()?;
            if cur_d <= target_d + 1e-6 || self.tick_work(1) {
                break;
            }
            let dk_nom = (cur_d - step_w).max(target_d);
            let near_thin = dk_nom < (2.0 * self.thr).max(r);

            if allow_closed_spiral {
                let fracs: &[f64] = &[1.0, 0.65, 0.42, 0.28, 0.18, 0.12];
                let mut closed_ok = false;
                let mut skipped_air_ring = false;
                for &frac in fracs {
                    if self.tick_work(self.poly_weight) {
                        break;
                    }
                    let dk = (cur_d - frac * step_w).max(target_d);
                    let off = make_off(dk)?;
                    if off.loops().len() != 1 {
                        break;
                    }
                    let ring = conformal_ring(&off.loops()[0], self.seg, self.s.climb);
                    if ring.len() < 3 || !ring.iter().all(|&p| domain.contains(p)) {
                        break;
                    }
                    let bites_any = ring.iter().any(|&p| !self.ras.disc_clear(p, r));
                    if !bites_any {
                        if !spiral.is_empty() {
                            cur_d = dk;
                            skipped_air_ring = true;
                            break;
                        }
                        continue;
                    }
                    let sc = pass_cut_scales(&ring, &self.thin_feats, self.height_mm, d, &self.policy);
                    let step_gap = (cur_d - dk).max(0.1 * step_w);
                    if self.tick_work(self.cell_weight) {
                        break;
                    }
                    let try_spiral_step = |st_ras: &Raster,
                                           sp: &[Point2],
                                           pre_close: Option<&[Point2]>|
                     -> Option<(Vec<Point2>, Raster, (f64, Point2))> {
                        let mut trial = st_ras.clone();
                        let mut add = Vec::new();
                        let mut wk_max = (0.0f64, Point2::new(0.0, 0.0));
                        if let Some(prev_ring) = pre_close
                            && prev_ring.len() >= 2
                        {
                            let at = nearest_idx(prev_ring, sp.last().copied().unwrap_or(prev_ring[0]));
                            let close: Vec<Point2> = prev_ring[at..].iter().chain(&prev_ring[1..=at]).copied().collect();
                            let mut w_close = Vec::with_capacity(close.len() + 1);
                            if let Some(&pe) = sp.last() {
                                w_close.push(pe);
                            }
                            w_close.extend_from_slice(&close);
                            if self.kept.crosses_any(&w_close) {
                                return None;
                            }
                            let wk = trial.walk_until(&w_close, self.read, self.bound + 1e-9);
                            if wk.0 > self.bound + 1e-9 {
                                return None;
                            }
                            note_worst(&mut wk_max, wk);
                            add.extend(close);
                        }
                        let from_opt = add.last().or_else(|| sp.last()).copied();
                        let ramp: Vec<Point2> = if let Some(fr) = from_opt {
                            ramp_onto(&ring, fr, step_gap, self.s.climb)
                        } else {
                            let m = match ring.last() {
                                Some(&last) if ring.len() > 2 && dist(ring[0], last) <= 1e-6 => ring.len() - 1,
                                _ => ring.len(),
                            };
                            let mut chosen: Option<Vec<Point2>> = None;
                            if let Some(si) = (0..m).find(|&i| trial.disc_clear(ring[i], r)) {
                                let cand: Vec<Point2> = (0..m).map(|j| ring[(si + j) % m]).collect();
                                if !self.kept.crosses_any(&cand) {
                                    chosen = Some(cand);
                                }
                            }
                            if let Some(c) = chosen {
                                c
                            } else {
                                let mut ramp_found: Option<Vec<Point2>> = None;
                                for &g in &[0.4 * step_gap, 0.8 * step_gap, step_gap + AIR_GAP] {
                                    let found_pt = ring
                                        .iter()
                                        .copied()
                                        .step_by((ring.len() / 24).max(1))
                                        .find(|&p| {
                                            let r_try = ramp_onto(&ring, p, g, self.s.climb);
                                            r_try.first().is_some_and(|&p0| {
                                                domain.contains(p0) && trial.disc_clear(p0, r) && !self.kept.crosses_any(&r_try)
                                            })
                                        });
                                    if let Some(p) = found_pt {
                                        ramp_found = Some(ramp_onto(&ring, p, g, self.s.climb));
                                        break;
                                    }
                                }
                                ramp_found.unwrap_or_else(|| ramp_onto(&ring, ring[0], step_gap + AIR_GAP, self.s.climb))
                            }
                        };
                        let &ramp0 = ramp.first()?;
                        let start_ok = from_opt.is_some() || (domain.contains(ramp0) && trial.disc_clear(ramp0, r));
                        let mut w_ramp = Vec::with_capacity(ramp.len() + 1);
                        if let Some(pe) = from_opt {
                            w_ramp.push(pe);
                        }
                        w_ramp.extend_from_slice(&ramp);
                        if !(start_ok && ramp.iter().all(|&p| domain.contains(p)) && !self.kept.crosses_any(&w_ramp)) {
                            return None;
                        }
                        let wk = trial.walk_until(&w_ramp, self.read, self.bound + 1e-9);
                        if wk.0 > self.bound + 1e-9 {
                            return None;
                        }
                        note_worst(&mut wk_max, wk);
                        add.extend(ramp);
                        let tail_keep = (ring.len() * 2 + 16).min(sp.len());
                        let mut check_sp = sp[sp.len() - tail_keep..].to_vec();
                        check_sp.extend_from_slice(&add);
                        if first_crossing(std::slice::from_ref(&check_sp)).is_some() {
                            return None;
                        }
                        Some((add, trial, wk_max))
                    };
                    let stepped = try_spiral_step(&self.ras, &spiral, None).or_else(|| {
                        last_closed_ring.as_deref().and_then(|pr| try_spiral_step(&self.ras, &spiral, Some(pr)))
                    });
                    if let Some((add, trial, wk)) = stepped {
                        note_worst(&mut self.worst, wk);
                        self.ras = trial;
                        self.record_balanced(&ring);
                        spiral.extend(add);
                        last_closed_ring = Some(ring);
                        spiral_sc = (spiral_sc.0.min(sc.0), spiral_sc.1.min(sc.1));
                        committed += 1;
                        cur_d = dk;
                        closed_ok = true;
                        break;
                    }
                }
                if closed_ok || skipped_air_ring {
                    continue;
                }
            }

            committed += flush_closed_spiral(self, &mut spiral, &mut last_closed_ring, spiral_sc)?;
            spiral_sc = (1.0, 1.0);
            cur_d = dk_nom;
            let dk = dk_nom;
            let off = make_off(dk)?;
            if off.is_empty() {
                continue;
            }

            let mut runs: Vec<Vec<Point2>> = Vec::new();
            for raw_loop in off.loops() {
                let ring = conformal_ring(raw_loop, self.seg, self.s.climb);
                let inside_and_bites: Vec<bool> = ring.iter().map(|&p| domain.contains(p) && !self.ras.disc_clear(p, r)).collect();
                if !inside_and_bites.iter().any(|&b| b) {
                    continue;
                }
                let grown = grow_inside(&inside_and_bites, &ring, domain, 2);
                for run in split_runs(&ring, &grown) {
                    if run.len() >= 2 {
                        runs.push(run);
                    }
                }
            }
            if runs.is_empty() {
                continue;
            }
            if let Some(pm) = prev_run_mid {
                runs.sort_by(|a, b| dist(a[a.len() / 2], pm).total_cmp(&dist(b[b.len() / 2], pm)));
            }
            for run in runs {
                if len(&run) < 0.4 * r && dk > 0.5 * r {
                    continue;
                }
                let sc = pass_cut_scales(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                let r_mid = run[run.len() / 2];
                for raw_piece in self.kept.split(&run) {
                    if raw_piece.len() < 2 || self.tick_work(1) {
                        continue;
                    }
                    let mut rem = raw_piece;
                    for _sub in 0..8 {
                        if rem.len() < 2 || self.tick_work(self.cell_weight) {
                            break;
                        }
                        let prepared = if self.ras.disc_clear(rem[0], r) {
                            rem.clone()
                        } else if let Some(led) = lead_from_air(
                            &rem,
                            &self.ras,
                            &self.kept,
                            self.center,
                            r,
                            step_w,
                            self.rim,
                            self.bound,
                            self.s.climb,
                        ) {
                            led
                        } else {
                            rem.clone()
                        };
                        let mut sub_trial = self.ras.clone();
                        let wk = sub_trial.walk_until(&prepared, self.read, self.bound + 1e-9);
                        let allow_retrace = near_thin || !self.thin_feats.is_empty();
                        if wk.0 <= self.bound + 1e-9 {
                            let near = prepared.clone();
                            if self.commit_piece(prepared, sc, true, allow_retrace)? {
                                prev_run_mid = Some(r_mid);
                                committed += 1;
                                self.record_balanced(&near);
                            }
                            break;
                        }
                        let mut pref_trial = self.ras.clone();
                        let (pref, _) = safe_prefix(&prepared, &mut pref_trial, self.read, self.bound + 1e-9);
                        let pref_len_mm = len(&pref);
                        if pref.len() >= 2 && self.ras.standing().saturating_sub(pref_trial.standing()) >= 4 {
                            let near = pref.clone();
                            if self.commit_piece(pref, sc, true, allow_retrace)? {
                                prev_run_mid = Some(r_mid);
                                committed += 1;
                                self.record_balanced(&near);
                            }
                        }
                        let Some(next_rem) = trim_front_prefix(&rem, pref_len_mm + 0.5 * r) else {
                            break;
                        };
                        rem = next_rem;
                    }
                }
            }
        }

        committed += flush_closed_spiral(self, &mut spiral, &mut last_closed_ring, spiral_sc)?;
        Ok(committed)
    }
}
