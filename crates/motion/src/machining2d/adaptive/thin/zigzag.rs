//! Single-component continuous conformal zig-zag clearing for split bay
//! crescents and exterior blank wings.
//!
//! Provenance: clean-room 2D offset contours (Held 1991). No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;
use crate::machining2d::slots::chord_clears;

use super::super::air_chain::split_runs;
use super::super::first_crossing;
use super::super::front::{densify, dist, len};
use super::fallback::{lead_from_air, safe_prefix};
use super::join::{note_worst, pass_cut_scales};
use super::ring_ops::{conformal_ring, is_convex_region};
use super::stage0::State;

impl State<'_> {
    /// Clear one connected residual stock component `comp` inside `domain` from
    /// outermost `target_part.offset(r + dk)` down to `stop_dist` as one
    /// continuous non-crossing zig-zag conformal pass.
    pub(super) fn clear_component_conformal_zigzag(
        &mut self,
        target_part: &Region,
        comp: &Region,
        domain: &Region,
        step_scale: f64,
        stop_dist: f64,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let w_nom = (self.w * step_scale).max(0.25 * self.w);
        let target_d = stop_dist.max(0.008);
        let comp_dom = comp.offset(r + 0.5 * w_nom)?.intersect(domain)?;
        if comp_dom.is_empty() {
            return Ok(0);
        }
        let Some((lo_c, hi_c)) = comp.bounds() else {
            return Ok(0);
        };
        let (lo_p, hi_p) = target_part.bounds().unwrap_or((lo_c, hi_c));
        let lo = Point2::new(lo_c.x.min(lo_p.x), lo_c.y.min(lo_p.y));
        let hi = Point2::new(hi_c.x.max(hi_p.x), hi_c.y.max(hi_p.y));
        let max_probe = dist(lo, hi) + r;
        let mut d_max = 0.0f64;
        let probe_step = (0.75 * w_nom).max(0.3);
        let mut probe_d = target_d;
        while probe_d <= max_probe {
            if self.tick_work(self.poly_weight) {
                return Ok(0);
            }
            let off = target_part.offset(r + probe_d)?;
            let mut touches = false;
            for l in off.loops() {
                let ring = densify(l.points(), self.seg.max(0.5), true);
                if ring.iter().any(|&p| comp_dom.contains(p) && !self.ras.disc_clear(p, r)) {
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
        if d_max <= target_d + 1e-4 {
            return Ok(0);
        }

        let target_is_convex = is_convex_region(target_part);
        let n_steps = ((d_max - target_d) / w_nom).ceil().max(1.0) as usize;
        let step_w = (d_max - target_d) / n_steps as f64;
        let mut chain: Vec<Point2> = Vec::new();
        let mut chain_sc = (1.0f64, 1.0f64);
        let mut committed = 0usize;

        let flush_chain = |st: &mut State<'_>, ch: &mut Vec<Point2>, sc: (f64, f64)| -> Result<usize, GenError> {
            if ch.len() < 2 {
                ch.clear();
                return Ok(0);
            }
            let path = std::mem::take(ch);
            for piece in st.kept.split(&path) {
                if piece.len() >= 2 && first_crossing(std::slice::from_ref(&piece)).is_none() {
                    st.erase_sweep(&piece)?;
                    st.kept.add(&piece);
                    st.passes.push(piece);
                    st.pass_scales.push(sc);
                    st.tail = Some(0);
                }
            }
            Ok(1)
        };

        let mut cur_d = d_max + step_w;
        let fracs: &[f64] = if target_is_convex { &[1.0] } else { &[1.0, 0.60, 0.36, 0.22] };
        for _step in 0..(n_steps * 5 + 16) {
            crate::cancel::check_inner()?;
            if cur_d <= target_d + 1e-6 || self.tick_work(1) {
                break;
            }
            let mut chosen_dk = (cur_d - step_w).max(target_d);
            let mut chosen_runs: Vec<Vec<Point2>> = Vec::new();
            for (fi, &frac) in fracs.iter().enumerate() {
                if self.tick_work(self.poly_weight) {
                    break;
                }
                let dk = (cur_d - frac * step_w).max(target_d);
                let fillet_r = (0.45 * r).min(0.45 * dk);
                let off = if target_is_convex || fillet_r <= 0.02 {
                    target_part.offset(r + dk)?
                } else {
                    let off_s = target_part.offset(r + dk + fillet_r)?.offset(-fillet_r)?;
                    if off_s.is_empty() { target_part.offset(r + dk)? } else { off_s }
                };
                if off.is_empty() {
                    continue;
                }
                let mut runs: Vec<Vec<Point2>> = Vec::new();
                for raw_loop in off.loops() {
                    let ring = conformal_ring(raw_loop, self.seg, self.s.climb);
                    let bites: Vec<bool> = ring.iter().map(|&p| comp_dom.contains(p) && !self.ras.disc_clear(p, r)).collect();
                    if !bites.iter().any(|&b| b) {
                        continue;
                    }
                    for run in split_runs(&ring, &bites) {
                        if run.len() >= 2 && len(&run) >= 0.25 * r {
                            runs.push(run);
                        }
                    }
                }
                let last_frac = fi + 1 == fracs.len();
                if runs.is_empty() {
                    chosen_dk = dk;
                    chosen_runs = runs;
                    break;
                }
                let fits_clean = last_frac || {
                    let mut all_ok = true;
                    for run in &runs {
                        if self.tick_work(self.cell_weight) {
                            all_ok = false;
                            break;
                        }
                        let mut tr = self.ras.clone();
                        let ok = if let Some(&pe) = chain.last() {
                            let d_fwd = dist(pe, run[0]);
                            let d_rev = run.last().map_or(f64::INFINITY, |&q| dist(pe, q));
                            let mut ws = Vec::with_capacity(run.len() + 1);
                            ws.push(pe);
                            if d_fwd <= d_rev {
                                ws.extend_from_slice(run);
                            } else {
                                ws.extend(run.iter().rev().copied());
                            }
                            tr.walk_until(&ws, self.read, self.bound + 1e-9).0 <= self.bound + 1e-9
                        } else {
                            tr.walk_until(run, self.read, self.bound + 1e-9).0 <= self.bound + 1e-9
                        };
                        if !ok {
                            all_ok = false;
                            break;
                        }
                    }
                    all_ok
                };
                if fits_clean {
                    chosen_dk = dk;
                    chosen_runs = runs;
                    break;
                }
            }
            cur_d = chosen_dk;
            let mut runs = chosen_runs;
            if runs.is_empty() {
                continue;
            }
            if let Some(&pe) = chain.last() {
                runs.sort_by(|a, b| {
                    let da = dist(pe, a[0]).min(a.last().map_or(f64::INFINITY, |&q| dist(pe, q)));
                    let db = dist(pe, b[0]).min(b.last().map_or(f64::INFINITY, |&q| dist(pe, q)));
                    da.total_cmp(&db)
                });
            } else {
                runs.sort_by(|a, b| len(b).total_cmp(&len(a)));
            }
            for run in runs {
                let sc = pass_cut_scales(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                for raw_piece in self.kept.split(&run) {
                    if raw_piece.len() < 2 || self.tick_work(self.cell_weight) {
                        continue;
                    }
                    let mut chained = false;
                    if let Some(&prev_end) = chain.last()
                        && let Some(&raw_last) = raw_piece.last()
                    {
                        let d_fwd = dist(prev_end, raw_piece[0]);
                        let d_rev = dist(prev_end, raw_last);
                        let mut rev_piece = raw_piece.clone();
                        rev_piece.reverse();
                        let candidates = if d_fwd <= d_rev {
                            [(&raw_piece, d_fwd), (&rev_piece, d_rev)]
                        } else {
                            [(&rev_piece, d_rev), (&raw_piece, d_fwd)]
                        };
                        for (cand, cd) in candidates {
                            if cd > 3.5 * d || !chord_clears(domain, prev_end, cand[0]) {
                                continue;
                            }
                            let mut walk_seg = Vec::with_capacity(cand.len() + 1);
                            walk_seg.push(prev_end);
                            walk_seg.extend_from_slice(cand);
                            if self.kept.crosses_any(&walk_seg) {
                                continue;
                            }
                            let mut trial = self.ras.clone();
                            let before = trial.standing();
                            let wk = trial.walk_until(&walk_seg, self.read, self.bound + 1e-9);
                            let (use_pts, use_ras, use_wk) = if wk.0 <= self.bound + 1e-9 {
                                (cand.clone(), trial, wk)
                            } else {
                                let mut pt_ras = self.ras.clone();
                                let (pref, pwk) = safe_prefix(&walk_seg, &mut pt_ras, self.read, self.bound + 1e-9);
                                if pref.len() >= 3 && self.ras.standing().saturating_sub(pt_ras.standing()) >= 4 {
                                    (pref[1..].to_vec(), pt_ras, pwk)
                                } else {
                                    continue;
                                }
                            };
                            if before.saturating_sub(use_ras.standing()) < 2 {
                                continue;
                            }
                            let tail_keep = (use_pts.len() * 3 + 64).min(chain.len());
                            let mut chk = chain[chain.len() - tail_keep..].to_vec();
                            chk.extend_from_slice(&use_pts);
                            if first_crossing(std::slice::from_ref(&chk)).is_none() {
                                note_worst(&mut self.worst, use_wk);
                                self.ras = use_ras;
                                if dist(prev_end, use_pts[0]) <= 1e-6 {
                                    chain.extend_from_slice(&use_pts[1..]);
                                } else {
                                    chain.extend(use_pts);
                                }
                                chain_sc = (chain_sc.0.min(sc.0), chain_sc.1.min(sc.1));
                                chained = true;
                                break;
                            }
                        }
                    }
                    if chained {
                        continue;
                    }
                    committed += flush_chain(self, &mut chain, chain_sc)?;
                    chain_sc = sc;
                    let prep = if self.ras.disc_clear(raw_piece[0], r) {
                        raw_piece
                    } else if let Some(led) = lead_from_air(
                        &raw_piece,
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
                        raw_piece
                    };
                    if self.kept.crosses_any(&prep) || first_crossing(std::slice::from_ref(&prep)).is_some() {
                        continue;
                    }
                    let mut trial = self.ras.clone();
                    let before = trial.standing();
                    let wk = trial.walk_until(&prep, self.read, self.bound + 1e-9);
                    let (use_pts, use_ras, use_wk) = if wk.0 <= self.bound + 1e-9 {
                        (prep, trial, wk)
                    } else {
                        let mut pt_ras = self.ras.clone();
                        let (pref, pwk) = safe_prefix(&prep, &mut pt_ras, self.read, self.bound + 1e-9);
                        if pref.len() >= 2 && self.ras.standing().saturating_sub(pt_ras.standing()) >= 4 {
                            (pref, pt_ras, pwk)
                        } else {
                            continue;
                        }
                    };
                    if before.saturating_sub(use_ras.standing()) >= 2 {
                        note_worst(&mut self.worst, use_wk);
                        self.ras = use_ras;
                        chain = use_pts;
                    }
                }
            }
        }

        committed += flush_chain(self, &mut chain, chain_sc)?;
        Ok(committed)
    }
}
