//! Shared thin-wall planning state (`State`) and checked Stage 0 exterior
//! air-side spiral for rectangular open-bay blanks.
//!
//! Provenance: clean-room 2D offset contours (Held 1991; Held & Spielberger 2009)
//! and prospective `WallMap` whisker guard. No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;

use super::super::air_uncross::Kept;
use super::super::raster::Raster;
use super::super::{AdaptivePlan, AdaptiveSpec, first_crossing, tidy};
use super::join::{nearest_idx, note_worst, pass_near_thin};
use super::policy::{SupportCap, ThinFeature, ThinWallPolicy};
use super::ring_ops::{conformal_ring, ramp_onto};
use super::wall_map::WallMap;

/// Gap outside the stock edge for the first air-side plunge (mm).
pub(super) const AIR_GAP: f64 = 0.005;

/// Cap on iterations per phase (Prime Directive: never hang).
const MAX_STEPS: usize = 600;

/// Minimum remaining stock area (in cells^2) worth planning another pass for.
pub(super) const MIN_REM_CELLS: f64 = 16.0;

/// Deterministic upper cap on weighted trial/offset operations per level.
const MAX_WORK_OPS: usize = 8_000;

/// Result of thin-wall-aware adaptive planning for one planar level.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ThinPlan {
    pub plan: AdaptivePlan,
    pub worst: (f64, Point2),
    pub thin_features: usize,
    pub half_moons: usize,
    pub balanced_rounds: usize,
    pub recommended_band_mm: Option<f64>,
}

/// Explicit outcome of `plan_thin_aware`: separates "not applicable" (silent
/// fallback so thick simple parts stay byte-for-byte unchanged) from "declined"
/// (named fallback note surfaced to the user).
#[derive(Clone, Debug)]
pub(crate) enum ThinOutcome {
    /// No open air access, or no thin features / open concave bays present.
    NotApplicable,
    /// A valid thin-wall-aware adaptive plan was constructed.
    Planned(Box<ThinPlan>),
    /// Thin-wall planning was applicable (or pre-screened past budget) and
    /// explicitly declined for the named reason.
    Declined(String),
}

/// Shared mutable planning state across all stages.
pub(super) struct State<'a> {
    pub(super) center: &'a Region,
    pub(super) part: &'a Region,
    pub(super) s: AdaptiveSpec,
    pub(super) height_mm: f64,
    pub(super) policy: ThinWallPolicy,
    pub(super) thin_feats: Vec<ThinFeature>,
    pub(super) wall_map: WallMap,
    pub(super) thr: f64,
    pub(super) w: f64,
    pub(super) seg: f64,
    pub(super) rim: f64,
    pub(super) bound: f64,
    pub(super) bite: f64,
    pub(super) read: (f64, f64, f64),
    pub(super) ras: Raster,
    pub(super) rem_mat: Region,
    pub(super) kept: Kept,
    pub(super) passes: Vec<Vec<Point2>>,
    pub(super) pass_scales: Vec<(f64, f64)>,
    pub(super) tail: Option<usize>,
    pub(super) worst: (f64, Point2),
    pub(super) reserved_caps: Vec<SupportCap>,
    pub(super) half_moons: usize,
    pub(super) balanced_rounds: usize,
    pub(super) work_ops: usize,
    pub(super) poly_weight: usize,
    pub(super) cell_weight: usize,
}

impl State<'_> {
    pub(super) fn over_work(&self) -> bool {
        self.work_ops >= MAX_WORK_OPS
    }

    pub(super) fn tick_work(&mut self, n: usize) -> bool {
        self.work_ops = self.work_ops.saturating_add(n);
        self.work_ops >= MAX_WORK_OPS
    }

    pub(super) fn record_balanced(&mut self, pts: &[Point2]) {
        if !self.thin_feats.is_empty() && pass_near_thin(pts, &self.thin_feats, self.height_mm, 2.0 * self.s.r, &self.policy) {
            self.balanced_rounds += 1;
        }
    }

    pub(super) fn active_mat(&self) -> Result<Region, GenError> {
        let mut m = self.rem_mat.clone();
        for cap in &self.reserved_caps {
            m = m.difference(&cap.shape)?;
        }
        Ok(m)
    }

    pub(super) fn erase_sweep(&mut self, pts: &[Point2]) -> Result<(), GenError> {
        if pts.len() < 2 {
            return Ok(());
        }
        let _ = self.tick_work(self.poly_weight * 2);
        let h = self.ras.h;
        let sw = Region::sweep(&[pts.to_vec()], self.s.r)?;
        self.rem_mat = tidy::tidy(&self.rem_mat.difference(&sw)?, 0.25 * h, 0.1 * h, 4.0 * h * h)?;
        Ok(())
    }
}

/// Stage 0 exterior air-side spiral with checked closing ring (load & crossing).
pub(super) fn run_stage0_air_spiral(st: &mut State<'_>, stock: &Region) -> Result<(), GenError> {
    let check_whisker = !st.thin_feats.is_empty() && st.thr > st.ras.h;
    let mut spiral: Vec<Point2> = Vec::new();
    let mut last_closed: Option<Vec<Point2>> = None;
    let mut cur_off = st.s.r;
    for step_idx in 0..MAX_STEPS {
        crate::cancel::check_inner()?;
        if st.tick_work(1) {
            break;
        }
        let mut accepted = None;
        for &frac in &[1.0, 0.75, 0.55] {
            let next_off = cur_off - frac * st.w;
            let front = stock.offset(next_off)?;
            if front.loops().len() != 1 {
                accepted = None;
                break;
            }
            let ring = conformal_ring(&front.loops()[0], st.seg, st.s.climb);
            if ring.len() < 3 || !ring.iter().all(|&p| st.center.contains(p)) {
                accepted = None;
                break;
            }
            let from = spiral.last().copied().unwrap_or(ring[0]);
            let gap = if step_idx == 0 { frac * st.w + AIR_GAP } else { frac * st.w };
            let ramp = ramp_onto(&ring, from, gap, st.s.climb);
            if step_idx == 0 && ramp.first().is_none_or(|&p0| !(st.center.contains(p0) && st.ras.disc_clear(p0, st.s.r))) {
                accepted = None;
                break;
            }
            if !ramp.iter().all(|&p| st.center.contains(p)) {
                continue;
            }
            let mut trial = st.ras.clone();
            let wk = trial.walk_until(&ramp, st.read, st.bound + 1e-9);
            if wk.0 <= st.bound + 1e-9 {
                if check_whisker {
                    if st.tick_work(st.poly_weight * 8) {
                        accepted = None;
                        break;
                    }
                    let mut close_trial = trial.clone();
                    let at = nearest_idx(&ring, ramp.last().copied().unwrap_or(ring[0]));
                    let close_pts: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
                    close_trial.walk(&close_pts, st.read.0, st.read.1, st.read.2);
                    let (_, pcs) = st.wall_map.describe_raster(&close_trial);
                    if pcs.iter().any(|p| p.thin && !p.backed) {
                        accepted = None;
                        break;
                    }
                }
                accepted = Some((next_off, ring, ramp, trial, wk));
                break;
            }
        }
        let Some((next_off, ring, ramp, trial, wk)) = accepted else {
            break;
        };
        note_worst(&mut st.worst, wk);
        st.ras = trial;
        spiral.extend(ramp);
        last_closed = Some(ring);
        cur_off = next_off;
    }
    if let Some(ring) = last_closed.take()
        && ring.len() >= 2
    {
        let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
        let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
        let mut walk_close = Vec::with_capacity(close.len() + 1);
        if let Some(&pe) = spiral.last() {
            walk_close.push(pe);
        }
        walk_close.extend_from_slice(&close);
        let mut check = spiral.clone();
        check.extend_from_slice(&close);
        if !st.kept.crosses_any(&walk_close) && first_crossing(std::slice::from_ref(&check)).is_none() {
            let mut trial = st.ras.clone();
            let wk = trial.walk_until(&walk_close, st.read, st.bound + 1e-9);
            if wk.0 <= st.bound + 1e-9 {
                note_worst(&mut st.worst, wk);
                st.ras = trial;
                spiral.extend(close);
            }
        }
    }
    if spiral.len() >= 2 {
        for piece in st.kept.split(&spiral) {
            if piece.len() >= 2 && first_crossing(std::slice::from_ref(&piece)).is_none() {
                st.erase_sweep(&piece)?;
                st.kept.add(&piece);
                st.passes.push(piece);
                st.pass_scales.push((1.0, 1.0));
                st.tail = Some(0);
            }
        }
    }
    Ok(())
}
