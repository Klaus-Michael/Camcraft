//! Horizontal-run evaluators for connected steep-wall components (`wall_sliver`).
//!
//! Two complementary checks keep every real overhanging surface while dismissing
//! vertical curved-wall tessellation chord slivers:
//! - Check 1 (`mark_same_lean_overhangs`): exact Z-envelope integral over
//!   edge-connected steep facets leaning in the same horizontal direction, so a
//!   wide planar vertical wall cannot dilute a narrow leaning tab.
//! - Check 2 (`mark_smooth_wall_overhangs`): consistently oriented smooth-wall
//!   signed-slope excursion `max R(z) - min R(z)` evaluated per local
//!   horizontal-normal direction, so opposite sides of a tilted cylinder never
//!   cancel while alternating chord sagittas on a true vertical curve do.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

use super::wall_sliver::{ALIGN_DOT, SLIVER_MAX_RUN, WallKind, WallNode, dot2};

/// Local horizontal-normal probe directions (15 deg spacing, +-25 deg hat)
/// for measuring local wall run around curved surfaces without circumference
/// cancellation.
const SECTOR_COUNT: usize = 24;
const SECTOR_COS_CUTOFF: f64 = 0.906_307_787_036_649_9; // cos(25 deg)

#[derive(Clone, Copy)]
struct ActiveSlope(f64, f64); // (slope, z_hi)
impl PartialEq for ActiveSlope { fn eq(&self, o: &Self) -> bool { self.0.to_bits() == o.0.to_bits() } }
impl Eq for ActiveSlope {}
impl PartialOrd for ActiveSlope { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for ActiveSlope { fn cmp(&self, o: &Self) -> Ordering { self.0.total_cmp(&o.0) } }

pub(super) fn mark_same_lean_overhangs(
    nodes: &[WallNode],
    adj: &[Vec<usize>],
    unreadable: &[bool],
) -> Vec<bool> {
    let n = nodes.len();
    let mut visited = vec![false; n];
    let mut keep = vec![false; n];
    let mut queue = VecDeque::new();
    let mut comp = Vec::new();

    for start in 0..n {
        if visited[start] || nodes[start].kind != WallKind::Steep {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        comp.clear();
        let mut any_unreadable = unreadable[start];

        while let Some(a) = queue.pop_front() {
            comp.push(a);
            for &b in &adj[a] {
                if !visited[b]
                    && nodes[b].kind == WallKind::Steep
                    && dot2(nodes[a].u_up, nodes[b].u_up) > ALIGN_DOT
                {
                    visited[b] = true;
                    any_unreadable |= unreadable[b];
                    queue.push_back(b);
                }
            }
        }

        let run = if any_unreadable { f64::INFINITY } else { same_lean_run(nodes, &comp) };
        if !run.is_finite() || run >= SLIVER_MAX_RUN {
            for &k in &comp {
                keep[k] = true;
            }
        }
    }
    keep
}

fn same_lean_run(nodes: &[WallNode], comp: &[usize]) -> f64 {
    if let &[only] = comp {
        let s = &nodes[only];
        return s.slope * (s.z_hi - s.z_lo);
    }
    let mut starts: Vec<(f64, f64, f64)> = Vec::with_capacity(comp.len());
    let mut zs: Vec<f64> = Vec::with_capacity(comp.len() * 2);
    for &k in comp {
        let s = &nodes[k];
        starts.push((s.z_lo, s.slope, s.z_hi));
        zs.push(s.z_lo);
        zs.push(s.z_hi);
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    zs.sort_by(f64::total_cmp);
    zs.dedup();

    let mut heap: BinaryHeap<ActiveSlope> = BinaryHeap::new();
    let mut cursor = 0usize;
    let mut run = 0.0;
    for pair in zs.windows(2) {
        let (z0, z1) = (pair[0], pair[1]);
        while let Some(&(z_lo, slope, z_hi)) = starts.get(cursor) {
            if z_lo > z0 { break; }
            heap.push(ActiveSlope(slope, z_hi));
            cursor += 1;
        }
        while heap.peek().is_some_and(|top| top.1 <= z0) {
            heap.pop();
        }
        if let Some(top) = heap.peek() {
            run += top.0 * (z1 - z0);
        }
    }
    run
}

pub(super) fn mark_smooth_wall_overhangs(
    nodes: &[WallNode],
    adj: &[Vec<usize>],
    unreadable: &[bool],
) -> Vec<bool> {
    let n = nodes.len();
    let mut signs = vec![0.0f64; n];
    let mut keep = vec![false; n];
    let mut queue = VecDeque::new();
    let mut comp = Vec::new();

    for start in 0..n {
        if signs[start] != 0.0 {
            continue;
        }
        signs[start] = 1.0;
        queue.push_back(start);
        comp.clear();
        let mut fail_closed = unreadable[start];

        while let Some(a) = queue.pop_front() {
            comp.push(a);
            let ha = [signs[a] * nodes[a].h[0], signs[a] * nodes[a].h[1]];
            for &b in &adj[a] {
                let d = dot2(ha, nodes[b].h);
                if d.abs() <= ALIGN_DOT {
                    continue;
                }
                let wanted = if d >= 0.0 { 1.0 } else { -1.0 };
                if signs[b] == 0.0 {
                    signs[b] = wanted;
                    fail_closed |= unreadable[b];
                    queue.push_back(b);
                } else if signs[b] != wanted {
                    fail_closed = true;
                }
            }
        }

        let run = if fail_closed { f64::INFINITY } else { smooth_wall_local_run(nodes, &comp, &signs) };
        if !run.is_finite() || run >= SLIVER_MAX_RUN {
            for &k in &comp {
                keep[k] = true;
            }
        }
    }
    keep
}

fn smooth_wall_local_run(nodes: &[WallNode], comp: &[usize], signs: &[f64]) -> f64 {
    if let &[only] = comp {
        let s = &nodes[only];
        return s.slope * (s.z_hi - s.z_lo);
    }
    let h0 = [signs[comp[0]] * nodes[comp[0]].h[0], signs[comp[0]] * nodes[comp[0]].h[1]];
    let planar = comp.iter().all(|&k| {
        let hk = [signs[k] * nodes[k].h[0], signs[k] * nodes[k].h[1]];
        dot2(hk, h0) >= 0.98
    });
    if planar {
        return weighted_profile_run(nodes, comp, signs, |_| 1.0);
    }
    let mut best = 0.0f64;
    for m in 0..SECTOR_COUNT {
        let th = std::f64::consts::TAU * m as f64 / SECTOR_COUNT as f64;
        let dir = [th.cos(), th.sin()];
        let run = weighted_profile_run(nodes, comp, signs, |hk| (dot2(hk, dir) - SECTOR_COS_CUTOFF).max(0.0));
        if !run.is_finite() || run >= SLIVER_MAX_RUN {
            return run;
        }
        best = best.max(run);
    }
    best
}

fn weighted_profile_run(
    nodes: &[WallNode],
    comp: &[usize],
    signs: &[f64],
    dir_weight: impl Fn([f64; 2]) -> f64,
) -> f64 {
    let mut events: Vec<(f64, f64, f64)> = Vec::with_capacity(comp.len() * 2);
    let (mut max_w, mut max_slope) = (0.0f64, 0.0f64);
    for &k in comp {
        let s = &nodes[k];
        let hk = [signs[k] * s.h[0], signs[k] * s.h[1]];
        let dw = dir_weight(hk);
        if dw <= 0.0 {
            continue;
        }
        let w = s.width * dw;
        let signed_slope = -(signs[k] * s.nz_sign) * s.slope;
        if !(w.is_finite() && w > 0.0 && signed_slope.is_finite()) {
            return f64::INFINITY;
        }
        max_w = max_w.max(w);
        max_slope = max_slope.max(s.slope);
        events.push((s.z_lo, w, w * signed_slope));
        events.push((s.z_hi, -w, -w * signed_slope));
    }
    if events.is_empty() {
        return 0.0;
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (mut cur_w, mut cur_ws) = (0.0f64, 0.0f64);
    let (mut r, mut r_min, mut r_max) = (0.0f64, 0.0f64, 0.0f64);
    let (mut i, mut prev_z) = (0usize, None::<f64>);
    while let Some(&(z, _, _)) = events.get(i) {
        if let Some(z0) = prev_z
            && z > z0
            && cur_w > max_w * 1e-12
        {
            let mean_slope = (cur_ws / cur_w).clamp(-max_slope, max_slope);
            r += mean_slope * (z - z0);
            r_min = r_min.min(r);
            r_max = r_max.max(r);
        }
        while let Some(&(ez, dw, dws)) = events.get(i) {
            if ez != z { break; }
            cur_w += dw;
            cur_ws += dws;
            i += 1;
        }
        prev_z = Some(z);
    }
    r_max - r_min
}
