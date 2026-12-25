//! Microlift pass joining, engagement-coupled per-pass feed scaling, and
//! shared polyline geometry helpers for thin-wall adaptive roughing.
//!
//! Provenance: uses CamCraft's clean-room microlift / free-space routing laws
//! (`lift_link`, `route`) and cross-section feed modulation (`section_feed_scale`).
//! No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::load::load_at_rim;
use crate::machining2d::slots::chord_clears;

use super::super::air_uncross::Kept;
use super::super::front::{densify, dist};
use super::super::lift_link::{GRAZE, LIFTS, Leg, LinkLaw, RAMP_RUN, Return, crosses_any, free_map, legs};
use super::super::lift_split::Piece;
use super::super::lift_swept::Swept;
use super::super::raster::Raster;
use super::super::{first_crossing, route};
use super::policy::{ThinFeature, ThinWallPolicy, section_feed_scale};

pub(super) type JoinedPlan = (Vec<Vec<Point2>>, Vec<Option<Return>>, Vec<f64>, (f64, Point2));

/// Minimum floor on modulated cutting feed near thin walls.
const MIN_FEED_SCALE: f64 = 0.5;

/// Whether any vertex of `pass` lies inside the protection zone around any thin feature.
pub(super) fn pass_near_thin(pass: &[Point2], feats: &[ThinFeature], height_mm: f64, d: f64, policy: &ThinWallPolicy) -> bool {
    feats.iter().any(|feat| {
        let thr = policy.threshold(height_mm, d, Some(feat.span_mm));
        let zone = (2.0 * thr).max(d);
        pass.iter().any(|&p| {
            p.x >= feat.bounds.0.x - zone
                && p.x <= feat.bounds.1.x + zone
                && p.y >= feat.bounds.0.y - zone
                && p.y <= feat.bounds.1.y + zone
        })
    })
}

/// Reduced `(load_scale, feed_scale)` for a pass based on proximity to detected
/// thin features. Returns `(1.0, 1.0)` outside all thin-feature zones.
pub(super) fn pass_cut_scales(
    pass: &[Point2],
    feats: &[ThinFeature],
    height_mm: f64,
    d: f64,
    policy: &ThinWallPolicy,
) -> (f64, f64) {
    if feats.is_empty() {
        return (1.0, 1.0);
    }
    let (mut ls, mut fs) = (1.0f64, 1.0f64);
    for feat in feats {
        let thr = policy.threshold(height_mm, d, Some(feat.span_mm));
        let zone = (2.0 * thr).max(d);
        let near = pass.iter().any(|&p| {
            p.x >= feat.bounds.0.x - zone
                && p.x <= feat.bounds.1.x + zone
                && p.y >= feat.bounds.0.y - zone
                && p.y <= feat.bounds.1.y + zone
        });
        if near {
            let (l, f) = policy.cut_scales(feat.thickness_mm, height_mm, d, Some(feat.span_mm));
            ls = ls.min(l);
            fs = fs.min(f);
        }
    }
    (ls, fs)
}

/// Join passes with microlift returns (direct -> routed -> high -> late) while
/// coupling each pass's feed multiplier to its actual measured engagement load
/// and thin-wall `(load_scale, feed_scale)` target via `section_feed_scale`.
#[allow(clippy::too_many_arguments)]
pub(super) fn join_thin_passes(
    ras0: &Raster,
    passes: &[Vec<Point2>],
    scales: &[(f64, f64)],
    center: &Region,
    (r, rim, step, bite, bound): (f64, f64, f64, f64, f64),
    optimal_load: f64,
    climb: bool,
) -> JoinedPlan {
    let d = 2.0 * r;
    let mut ras = ras0.clone();
    let mut swept = Swept::new(r);
    let mut links: Vec<Vec<Leg>> = Vec::new();
    let mut joins = Vec::with_capacity(passes.len());
    let mut out = Vec::with_capacity(passes.len());
    let mut out_scales = Vec::with_capacity(passes.len());
    let mut worst = (0.0f64, Point2::new(0.0, 0.0));

    let mut kept = Kept::default();
    for (k, pass) in passes.iter().enumerate() {
        kept.add_as(pass, k);
    }
    let mut hops = 0usize;
    let hop_cap = crate::machining2d::pocket_hsm::HOP_BUDGET + 4;
    for (k, pass) in passes.iter().enumerate() {
        let lead = synthetic_lead(pass, center, &ras, (r, rim, step, bite), climb);
        let mut piece = Piece { pts: pass.clone(), lead, tail: Vec::new(), fine: None };
        let from = k.checked_sub(1).and_then(|j| out.get(j)).and_then(|p: &Vec<Point2>| p.last()).copied();
        let join = match from {
            Some(a) if pass.len() >= 2 && hops <= hop_cap => {
                let law = LinkLaw { ras: &ras, center, links: &links, swept: &swept, r, rim, step, bite, orbit: (a, 0.0) };
                troch_return(&ras, center, a, pass[0], &links, r)
                    .or_else(|| law.find(a, &[], &piece, None))
                    .or_else(|| {
                        let map = free_map(&ras);
                        law.find(a, &[], &piece, Some(&map))
                            .or_else(|| routed_troch_return(&ras, &map, center, a, pass[0], &links, r))
                    })
                    .or_else(|| law.high(&piece))
                    .or_else(|| {
                        let mut trial = piece.clone();
                        let ret = law.late(a, &[], &mut trial)?;
                        if kept.crosses_but(&trial.pts, k) || first_crossing(std::slice::from_ref(&trial.pts)).is_some() {
                            return None;
                        }
                        let mut r_chk = ras.clone();
                        if r_chk.walk_until(&trial.pts, (r, rim, step), bound + 1e-9).0 > bound + 1e-9 {
                            return None;
                        }
                        kept.add_as(&trial.pts, k);
                        piece = trial;
                        Some(ret)
                    })
                    .map(|ret| (legs(a, &ret), ret))
            }
            _ => None,
        };
        if k > 0 && join.is_none() {
            hops += 1;
        }
        joins.push(join.map(|(lg, ret)| {
            links.push(lg);
            ret
        }));
        let wk = ras.walk(&piece.pts, r, rim, step);
        note_worst(&mut worst, wk);
        swept.cut(&piece.pts);
        let (load_scale, base_fs) = scales.get(k).copied().unwrap_or((1.0, 1.0));
        let eff_fs = if base_fs < 1.0 - 1e-6 || load_scale < 1.0 - 1e-6 {
            let pass_load = load_at_rim(wk.0, d, rim);
            let target_load = (optimal_load * load_scale).max(1e-6);
            let eng_fs = section_feed_scale(pass_load, target_load, MIN_FEED_SCALE);
            base_fs.min(eng_fs).clamp(MIN_FEED_SCALE, 1.0)
        } else {
            1.0
        };
        out.push(piece.pts);
        out_scales.push(eff_fs);
    }
    (out, joins, out_scales, worst)
}

fn troch_return(ras: &Raster, center: &Region, a: Point2, b: Point2, links: &[Vec<Leg>], r: f64) -> Option<Return> {
    let rad = (r - GRAZE - ras.h).max(0.0);
    if !ras.stock_clear(b, rad) {
        return None;
    }
    let mut ret = Return { lift: LIFTS[0], high: false, up: Vec::new(), via: Vec::new(), down: vec![b] };
    let lg = legs(a, &ret);
    for l in &lg {
        if dist(l.0, l.1) >= 1e-9 && (!chord_clears(center, l.0, l.1) || !ras.capsule_clear(l.0, l.1, rad)) {
            return None;
        }
    }
    for lift in LIFTS {
        ret.lift = lift;
        if !crosses_any(&legs(a, &ret), links) {
            return Some(ret);
        }
    }
    None
}

fn routed_troch_return(
    ras: &Raster,
    clear: &[f64],
    center: &Region,
    a: Point2,
    b: Point2,
    links: &[Vec<Leg>],
    r: f64,
) -> Option<Return> {
    let rad = (r - GRAZE - ras.h).max(0.0);
    if !ras.stock_clear(b, rad) {
        return None;
    }
    let leg_ok = |u: Point2, v: Point2| {
        dist(u, v) < route::ZERO_LEG || (chord_clears(center, u, v) && ras.capsule_clear(u, v, rad))
    };
    let via = route::route(ras, clear, a, b, (rad, (a, 0.0), 0.0), &leg_ok)?;
    let mut ret = Return { lift: LIFTS[0], high: false, up: Vec::new(), via, down: vec![b] };
    for l in legs(a, &ret) {
        if dist(l.0, l.1) >= 1e-9 && (!chord_clears(center, l.0, l.1) || !ras.capsule_clear(l.0, l.1, rad)) {
            return None;
        }
    }
    for lift in LIFTS {
        ret.lift = lift;
        if !crosses_any(&legs(a, &ret), links) {
            return Some(ret);
        }
    }
    None
}

fn synthetic_lead(
    pass: &[Point2],
    center: &Region,
    ras: &Raster,
    (r, rim, step, bite): (f64, f64, f64, f64),
    climb: bool,
) -> Vec<Point2> {
    let (Some(&p0), Some(&p1)) = (pass.first(), pass.get(1)) else { return Vec::new() };
    let l = dist(p0, p1);
    if !l.is_finite() || l <= 1e-9 {
        return Vec::new();
    }
    let t = Point2::new((p1.x - p0.x) / l, (p1.y - p0.y) / l);
    let n = pass_normal(pass, 0, climb);
    for &raw in &[Point2::new(-t.x, -t.y), n, Point2::new(n.x - t.x, n.y - t.y)] {
        let dl = raw.x.hypot(raw.y).max(1e-9);
        let (dx, dy) = (raw.x / dl, raw.y / dl);
        for &mult in &[3.0, 1.5] {
            let run = mult * RAMP_RUN;
            let st = Point2::new(p0.x + dx * run, p0.y + dy * run);
            if center.contains(st) && chord_clears(center, st, p0) && ras.stock_clear(st, r) {
                let cand = densify(&[st, p0], RAMP_RUN / 4.0, false);
                if ras.peek(&cand, rim, step) <= bite {
                    return cand;
                }
            }
        }
    }
    let run = 3.0 * RAMP_RUN;
    for &raw in &[Point2::new(-t.x, -t.y), n] {
        let dl = raw.x.hypot(raw.y).max(1e-9);
        let st = Point2::new(p0.x + raw.x / dl * run, p0.y + raw.y / dl * run);
        if center.contains(st) && chord_clears(center, st, p0) {
            return densify(&[st, p0], RAMP_RUN / 4.0, false);
        }
    }
    Vec::new()
}

pub(super) fn pass_normal(pts: &[Point2], i: usize, climb: bool) -> Point2 {
    if pts.len() < 2 {
        return Point2::new(0.0, 1.0);
    }
    let idx = i.min(pts.len() - 1);
    let a = pts[idx.saturating_sub(1)];
    let b = pts[(idx + 1).min(pts.len() - 1)];
    let (tx, ty) = (b.x - a.x, b.y - a.y);
    let l = tx.hypot(ty).max(1e-12);
    if climb { Point2::new(-ty / l, tx / l) } else { Point2::new(ty / l, -tx / l) }
}

pub(super) fn nearest_idx(ring: &[Point2], p: Point2) -> usize {
    if ring.len() < 2 {
        return 0;
    }
    let n = ring.len() - 1;
    (0..n).min_by(|&i, &j| dist(ring[i], p).total_cmp(&dist(ring[j], p))).unwrap_or(0)
}

pub(super) fn note_worst(worst: &mut (f64, Point2), w: (f64, Point2)) {
    if w.0 > worst.0 {
        *worst = w;
    }
}
