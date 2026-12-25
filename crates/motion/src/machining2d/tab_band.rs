//! #2562: whole-model contour tabs across a band boundary. Each band of a
//! whole-model contour (#2460) fits the tab windows of its own rings. A
//! deeper band's ring is the outer one (its outline is the silhouette of
//! all above it), so its tabs hold the part. Where a band boundary is
//! inside the tab height, a ring of a band above is cut at tabbed levels
//! too; where it runs nearer than the tool diameter to a deeper ring's tab,
//! its kerf takes the tab down to the boundary. Each ring of a band above
//! therefore gets windows lined up on the tab cores of the bands below:
//! its cuts (walk and leads) keep a tool diameter off each core, so the
//! cutter disc stays a tool radius off it and the tab keeps its height.
//! A ring that cannot keep off stands whole under the tab top, by name.
//! Plane geometry, segment-to-segment distance; our own code.

use std::collections::HashMap;

use crate::geo2d::{Loop, Point2};

use super::contour::PreparedBand;
use super::contour_depth::Ladder;
use super::contour_params::{ContourParams, Side};
use super::contour_start::seat;
use super::contour_whole_fence::Planned;
use super::fillet::Legal;
use super::ring::{Ring, walked};
use super::tab_bridge::{Cut, SLACK, TabFit, at_seat, held, poly_dist, tab_cuts};
use super::tab_clear::fit_loops;

/// Rounds of growth before a ring is named as not keeping off.
const ROUNDS: usize = 64;

fn is_tabbed(p: &ContourParams, z: f64) -> bool {
    p.tab_count > 0 && z < p.bottom_z + p.tab_height
}

/// The lead room of `band`, as `emit_band` reads it.
pub(super) fn legal_of<'a>(band: &'a PreparedBand, p: &ContourParams) -> Legal<'a> {
    let inside = p.side == Side::Inside;
    Legal { region: band.room.as_ref().unwrap_or(&band.center), inside, air_left: Some(p.climb) }
}

/// Each ring of `loops` seated as its tabbed levels walk it (`tab_clear::fit_loops`).
pub(super) fn seated(loops: &[Loop], pick: Option<(usize, Point2)>, p: &ContourParams, legal: &Legal) -> Vec<Ring> {
    let mut scratch = Vec::new();
    loops
        .iter()
        .enumerate()
        .map(|(li, l)| {
            let (pts, _) = super::tab_round::ring(walked(l.points(), p.climb == legal.inside, legal.inside), p, legal);
            let picked = pick.filter(|&(pi, _)| pi == li).map(|(_, q)| q);
            Ring::new(seat(pts, picked, true, false, p, legal, &mut scratch))
        })
        .collect()
}

/// The tabbed levels (`f64::to_bits`) each ring of `band` is cut at.
fn tab_levels(band: &PreparedBand, lad: &Ladder, p: &ContourParams) -> Vec<Vec<u64>> {
    (0..band.loops.len()).map(|li| lad.ring(li).iter().filter(|&&z| is_tabbed(p, z)).map(|z| z.to_bits()).collect()).collect()
}

/// The tab windows of every ring of a band (`tab_clear::fit_loops`), each
/// ring's cuts kept off the tab cores of the bands below (`band.below`),
/// and the tabbed levels of each ring.
pub(super) fn band_fits(
    band: &PreparedBand,
    lad: &Ladder,
    pick: Option<(usize, Point2)>,
    p: &ContourParams,
    legal: &Legal,
) -> (Vec<Vec<u64>>, HashMap<usize, TabFit>) {
    let levels = tab_levels(band, lad, p);
    let mut fits = fit_loops(&band.loops, &levels, pick, p, legal);
    if !band.below.is_empty() && !fits.is_empty() {
        let rings = seated(&band.loops, pick, p, legal);
        for (&li, fit) in fits.iter_mut() {
            let (Some(ring), Some(lv)) = (rings.get(li), levels.get(li)) else { continue };
            if !lv.is_empty() {
                keep_off(ring, fit, &band.below, pick.is_some_and(|(pi, _)| pi == li), p, legal);
            }
        }
    }
    (levels, fits)
}

/// Gives each planned band the tab cores of the bands below it. The rooms
/// must be set: the fit reads them, as the emit does.
pub(super) fn line_up(planned: &mut [Planned], p: &ContourParams) {
    if p.tab_count == 0 || planned.len() < 2 {
        return;
    }
    let cores: Vec<Vec<Vec<Point2>>> = planned.iter().map(|pl| band_cores(pl, p)).collect();
    for (i, pl) in planned.iter_mut().enumerate() {
        pl.band.below = cores.iter().skip(i + 1).flatten().cloned().collect();
    }
}

/// The tab cores of a band's rings, as first fitted: each window between
/// two keeps less a tool radius at each end (the cut's own disc reaches
/// that far), on the tool-centre ring.
fn band_cores(pl: &Planned, p: &ContourParams) -> Vec<Vec<Point2>> {
    let legal = legal_of(&pl.band, p);
    let levels = tab_levels(&pl.band, &pl.lad, p);
    let fits = fit_loops(&pl.band.loops, &levels, pl.pick, p, &legal);
    if fits.is_empty() {
        return Vec::new();
    }
    let rings = seated(&pl.band.loops, pl.pick, p, &legal);
    let r = p.tool_diameter * 0.5;
    let mut out = Vec::new();
    for (li, ring) in rings.iter().enumerate() {
        let Some(fit) = fits.get(&li).filter(|_| levels.get(li).is_some_and(|v| !v.is_empty())) else { continue };
        for (from, to) in windows(ring, &fit.keeps) {
            if to - from > 2.0 * r {
                out.push(ring.arc_between(from + r, to - r));
            }
        }
    }
    out
}

/// The windows between `keeps` on `ring` (arc position from, to; `to`
/// may pass the ring's length).
fn windows(ring: &Ring, keeps: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let l = ring.len;
    let mut ks: Vec<(f64, f64)> = keeps.to_vec();
    ks.sort_by(|x, y| x.0.rem_euclid(l).total_cmp(&y.0.rem_euclid(l)));
    let m = ks.len();
    (0..m)
        .filter_map(|j| {
            let end = ks[j].1;
            let gap = (ks[(j + 1) % m].0 - end).rem_euclid(l);
            (gap > 0.0 && (m > 1 || ks[j].1 - ks[j].0 < l)).then_some((end, end + gap))
        })
        .collect()
}

/// The arc intervals of `ring` whose points come nearer than `reach` to a
/// core, each widened by one sample step.
fn near_cores(ring: &Ring, cores: &[Vec<Point2>], reach: f64) -> Vec<(f64, f64)> {
    let l = ring.len;
    let steps = ((l / 0.05).ceil() as usize).clamp(64, 200_000);
    let h = l / steps as f64;
    // Each core's box grown by `reach`: a ring point outside it is not near (a long ring stays cheap).
    let boxes: Vec<(f64, f64, f64, f64)> = cores
        .iter()
        .map(|c| c.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, q| {
            (b.0.min(q.x - reach), b.1.min(q.y - reach), b.2.max(q.x + reach), b.3.max(q.y + reach))
        }))
        .collect();
    let hit = |s: f64| {
        let q = ring.at(s);
        // A NaN distance is not clear: it reads as near.
        let near = |c: &[Point2]| {
            let g = poly_dist(&[q], c);
            g.is_nan() || g < reach
        };
        cores.iter().zip(&boxes).any(|(c, b)| q.x >= b.0 && q.x <= b.2 && q.y >= b.1 && q.y <= b.3 && near(c))
    };
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut open: Option<f64> = None;
    for k in 0..=steps {
        let s = k as f64 * h;
        match (hit(s), open) {
            (true, None) => open = Some(s - h),
            (false, Some(a)) => {
                out.push((a, s));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(a) = open {
        out.push((a, l + h));
    }
    out
}

/// Lines the windows of `ring` up on `cores`: its keeps lose every arc
/// whose cut (walk and leads) comes nearer than a tool diameter to a
/// core, grown until none does. A ring that keeps nothing, or that never
/// keeps off, stands whole under the tab top with a `tabs:` note; a picked
/// start that falls in a window is named.
fn keep_off(ring: &Ring, fit: &mut TabFit, cores: &[Vec<Point2>], picked: bool, p: &ContourParams, legal: &Legal) {
    keep_off_in(ring, fit, cores, picked, p, legal, ROUNDS);
}

fn keep_off_in(ring: &Ring, fit: &mut TabFit, cores: &[Vec<Point2>], picked: bool, p: &ContourParams, legal: &Legal, rounds: usize) {
    let d = p.tool_diameter;
    if fit.keeps.is_empty() || !(ring.len > 0.0 && ring.len.is_finite()) || !(d > 0.0 && d.is_finite()) {
        return;
    }
    let own = windows(ring, &fit.keeps);
    let mut reach = d;
    let mut worst = None;
    for _ in 0..rounds {
        let forced = near_cores(ring, cores, reach);
        let ws: Vec<(f64, f64)> = own.iter().chain(&forced).copied().collect();
        let keeps = if forced.is_empty() { fit.keeps.clone() } else { ring.keeps_from_windows(&ws) };
        let Some(gap) = nearest(ring, &keeps, cores, p, legal) else {
            *fit = held(p, "every cut of this loop at the tabbed levels runs into the tab of the band below".into());
            return;
        };
        if gap.0 >= d - SLACK {
            if picked && fit.keeps.first().is_some_and(|&k| at_seat(ring, k)) && keeps.first().is_some_and(|&k| !at_seat(ring, k)) {
                let (a, b) = (ring.at(0.0), keeps.first().map_or(ring.at(0.0), |k| ring.at(k.0)));
                fit.notes.push(format!(
                    "tabs: the start point ({:.3}, {:.3}) is beside a tab of the band below; the tabbed levels \
                     start at ({:.3}, {:.3}) instead, so that tab keeps its height",
                    a.x, a.y, b.x, b.y
                ));
            }
            fit.keeps = keeps;
            return;
        }
        worst = Some(gap.1);
        reach += (d - gap.0).max(d * 0.01);
    }
    let at = worst.map(|q| format!(" near ({:.3}, {:.3})", q.x, q.y)).unwrap_or_default();
    *fit = held(p, format!("this loop's cuts cannot keep a tool diameter off the tab of the band below{at}"));
}

/// The nearest approach of the cuts of `keeps` (lead-in, walk, lead-out)
/// to a core, and where; `None` when no keep cuts anything.
fn nearest(ring: &Ring, keeps: &[(f64, f64)], cores: &[Vec<Point2>], p: &ContourParams, legal: &Legal) -> Option<(f64, Point2)> {
    let cuts: Vec<Cut> = tab_cuts(ring, keeps, p, legal).into_iter().map(|(_, c)| c).collect();
    if cuts.is_empty() {
        return None;
    }
    let mut best = (f64::INFINITY, ring.at(0.0));
    for c in &cuts {
        for core in cores {
            for part in [&c.lead_in, &c.walk, &c.lead_out] {
                let g = poly_dist(part, core);
                // A NaN distance is not clear: it reads as a touch.
                let g = if g.is_nan() { 0.0 } else { g };
                if g < best.0 {
                    best = (g, core[core.len() / 2]);
                }
            }
        }
    }
    Some(best)
}

#[cfg(test)]
#[path = "tab_band_tests.rs"]
mod tests;
