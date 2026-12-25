//! Morphing hull-to-part closed spiral and exterior blank-wing clearing for
//! rounded and non-convex shapes (`tall-web`, `c-pocket`).
//!
//! Provenance: clean-room morphological closing contours (Held 1991; Held &
//! Spielberger 2009). No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;
use crate::machining2d::pocket_hsm::components;

use super::super::first_crossing;
use super::super::front::{densify, dist};
use super::super::raster::Raster;
use super::join::{nearest_idx, note_worst, pass_cut_scales};
use super::ring_ops::conformal_ring;
use super::stage0::{MIN_REM_CELLS, State};

impl State<'_> {
    /// Smoothly morph from `hull.offset(r + hull_stop)` down to `part.offset(r + 0.008)`
    /// inside one continuous unbroken closed spiral by monotonically shrinking
    /// the rolling-ball closing radius `f` from `f_max` to `0.42 * r`.
    pub(super) fn run_morph_hull_to_part_spiral(&mut self, hull: &Region, domain: &Region, hull_stop: f64) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let hull_inner = hull.offset(r + hull_stop - 0.02)?;
        if hull_inner.is_empty() {
            return Ok(0);
        }
        let d0 = (hull_stop - 0.06).max(0.10);
        let d1 = 0.008;
        let f_min = 0.42 * r;
        let f_max = 80.0f64.max(12.0 * r);

        let mut spiral: Vec<Point2> = Vec::new();
        let mut last_ring: Option<Vec<Point2>> = None;
        let mut spiral_sc = (1.0f64, 1.0f64);
        let mut t = 0.0f64;

        for _step in 0..240 {
            crate::cancel::check_inner()?;
            if t >= 1.0 - 1e-6 || self.tick_work(1) {
                break;
            }
            let mut stepped = false;
            for &dt in &[0.12, 0.075, 0.045, 0.025, 0.012, 0.006] {
                if self.tick_work(self.poly_weight) {
                    break;
                }
                let nt = (t + dt).min(1.0);
                let dk = d0 * (1.0 - nt) + d1 * nt;
                let f = f_max * (f_min / f_max).powf(nt);
                let raw = self.part.offset(r + dk + f)?.offset(-f)?;
                let reg = raw.intersect(&hull_inner)?;
                if reg.loops().len() != 1 {
                    continue;
                }
                let ring = conformal_ring(&reg.loops()[0], self.seg, self.s.climb);
                if ring.len() < 4 || !ring.iter().all(|&p| domain.contains(p)) {
                    continue;
                }
                let sc = pass_cut_scales(&ring, &self.thin_feats, self.height_mm, d, &self.policy);
                let m = match ring.last() {
                    Some(&last) if ring.len() > 2 && dist(ring[0], last) <= 1e-6 => ring.len() - 1,
                    _ => ring.len(),
                };
                if m < 4 {
                    continue;
                }
                let try_step = |st_ras: &Raster, sp: &[Point2]| -> Option<(Vec<Point2>, Raster, (f64, Point2))> {
                    let from_opt = sp.last().copied();
                    let leads: &[usize] = if from_opt.is_some() { &[4, 2, 6, 1] } else { &[0] };
                    for &lead in leads {
                        let mut trial = st_ras.clone();
                        let ramp: Vec<Point2> = if let Some(fr) = from_opt {
                            let at = nearest_idx(&ring, fr);
                            let start = (at + lead) % m;
                            (0..m).map(|j| ring[(start + j) % m]).collect()
                        } else {
                            ring[..m].to_vec()
                        };
                        let mut wr = Vec::with_capacity(ramp.len() + 1);
                        if let Some(pe) = from_opt {
                            wr.push(pe);
                        }
                        wr.extend_from_slice(&ramp);
                        if !(ramp.iter().all(|&p| domain.contains(p)) && !self.kept.crosses_any(&wr)) {
                            continue;
                        }
                        let wk = trial.walk_until(&wr, self.read, self.bound + 1e-9);
                        if wk.0 > self.bound + 1e-9 {
                            continue;
                        }
                        let tail_keep = (m * 2 + 16).min(sp.len());
                        let mut chk = sp[sp.len() - tail_keep..].to_vec();
                        chk.extend_from_slice(&ramp);
                        if first_crossing(std::slice::from_ref(&chk)).is_some() {
                            continue;
                        }
                        return Some((ramp, trial, wk));
                    }
                    None
                };
                if let Some((add, trial, wk)) = try_step(&self.ras, &spiral) {
                    note_worst(&mut self.worst, wk);
                    self.ras = trial;
                    self.record_balanced(&ring);
                    spiral.extend(add);
                    last_ring = Some(ring);
                    spiral_sc = (spiral_sc.0.min(sc.0), spiral_sc.1.min(sc.1));
                    t = nt;
                    stepped = true;
                    break;
                }
            }
            if !stepped {
                break;
            }
        }

        if let Some(ring) = last_ring.take()
            && ring.len() >= 2
        {
            let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
            let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
            let mut wc = Vec::with_capacity(close.len() + 1);
            if let Some(&pe) = spiral.last() {
                wc.push(pe);
            }
            wc.extend_from_slice(&close);
            let mut chk = spiral.clone();
            chk.extend_from_slice(&close);
            if !self.kept.crosses_any(&wc) && first_crossing(std::slice::from_ref(&chk)).is_none() {
                let mut trial = self.ras.clone();
                let wk = trial.walk_until(&wc, self.read, self.bound + 1e-9);
                if wk.0 <= self.bound + 1e-9 {
                    note_worst(&mut self.worst, wk);
                    self.ras = trial;
                    spiral.extend(close);
                }
            }
        }
        if spiral.len() >= 2 {
            self.erase_sweep(&spiral)?;
            self.kept.add(&spiral);
            self.passes.push(spiral);
            self.pass_scales.push(spiral_sc);
            self.tail = Some(0);
            return Ok(1);
        }
        Ok(0)
    }

    /// Clear exterior blank wings outside the largest `hull.offset(r + d)` that
    /// fits strictly inside `center` so the subsequent conformal spiral starts
    /// cleanly in open air without fragmented corner passes.
    pub(super) fn clear_wings_outside_inscribed(&mut self, stock: &Region, hull: &Region) -> Result<Option<f64>, GenError> {
        let Some((lo_s, hi_s)) = stock.bounds() else {
            return Ok(None);
        };
        let r = self.s.r;
        let d = 2.0 * r;
        let w = self.w;
        let seg = self.seg;
        let center = self.center;
        let mut lo_d = 0.0f64;
        let mut hi_d = dist(lo_s, hi_s);
        let fits = |dk: f64| -> Result<bool, GenError> {
            let off = hull.offset(r + dk)?;
            Ok(off.loops().len() == 1
                && densify(off.loops()[0].points(), seg.max(0.5), true)
                    .iter()
                    .all(|&p| center.contains(p)))
        };
        if !fits(0.02)? {
            return Ok(None);
        }
        for _ in 0..14 {
            let mid = 0.5 * (lo_d + hi_d);
            if fits(mid)? {
                lo_d = mid;
            } else {
                hi_d = mid;
            }
        }
        if lo_d <= (1.8 * self.thr).max(2.0 * w) {
            return Ok(None);
        }
        let wing_stop = lo_d + 0.25 * w;
        let wings = self.rem_mat.difference(&hull.offset(wing_stop)?)?;
        let erode_r = (0.25 * d).max(1.2);
        let wings_eroded = wings.offset(-erode_r)?;
        let wing_src = if wings_eroded.is_empty() { &wings } else { &wings_eroded };
        let mut wing_pcs: Vec<Region> = components(wing_src)?
            .into_iter()
            .filter(|c| c.area() >= MIN_REM_CELLS * self.ras.h * self.ras.h)
            .collect();
        wing_pcs.sort_by(|a, b| b.area().total_cmp(&a.area()));
        let pad = (0.08 * r).clamp(0.10, 0.35);
        for wing in &wing_pcs {
            if self.over_work() {
                break;
            }
            let expanded = if wings_eroded.is_empty() {
                wing.clone()
            } else {
                let ex = wing.offset(erode_r + pad)?.intersect(&wings)?;
                if ex.is_empty() { wing.clone() } else { ex }
            };
            self.clear_component_conformal_zigzag(hull, &expanded, center, 1.0, wing_stop)?;
        }
        // Any wing strip thinner than `2 * erode_r` (erased by the bridge-severing
        // erosion above) must still be cleared before the first closed ring at `lo_d`,
        // otherwise that ring would bite > optimal_load on the un-cleared strip.
        if !wings_eroded.is_empty() && !self.over_work() {
            let rem_wings = self.rem_mat.difference(&hull.offset(wing_stop)?)?;
            for rw in components(&rem_wings)? {
                if self.over_work() {
                    break;
                }
                if rw.area() >= MIN_REM_CELLS * self.ras.h * self.ras.h {
                    self.clear_component_conformal_zigzag(hull, &rw, center, 1.0, wing_stop)?;
                }
            }
        }
        Ok(Some(lo_d))
    }
}
