//! Independent sequence replay audit (`audit_passes`) for thin-wall roughing.
//!
//! Walks every emitted toolpath pass onto a fresh copy of the initial stock
//! raster, tracking persistent standing-stock piece IDs across stretches to
//! detect unsupported slivers thinned across multiple stretches, wrapped
//! singularities (`wrap > trigger`, zero attachment), unresolved unsafe thin
//! remnants at end of cut, and side-backing imbalance on thin features.
//!
//! Provenance: clean-room replay monitor matching our earlier prototype's
//! sliver/singularity/imbalance audit definitions. No vendor material consulted.

use std::collections::{HashMap, HashSet};

use crate::geo2d::Point2;

use super::super::front::dist;
use super::super::raster::Raster;
use super::policy::{AuditSummary, PieceMetrics, ThinFeature, ThinWallPolicy};
use super::wall_map::WallMap;

/// Replay `passes` (cutter-center polylines) on a fresh copy of `ras0` and
/// count unsupported thin slivers, wrapped singularities, unresolved unsafe
/// pieces, and maximum two-sided backing imbalance across `thin_features`.
pub(crate) fn audit_passes(
    ras0: &Raster,
    passes: &[Vec<Point2>],
    tool_radius: f64,
    height_mm: f64,
    policy: ThinWallPolicy,
    thin_features: &[ThinFeature],
) -> AuditSummary {
    let diameter = 2.0 * tool_radius;
    let h = ras0.h;
    let monitor = WallMap::from_raster(ras0, height_mm, diameter, policy);
    let step_dist = (2.0 * h).max(0.5 * diameter);

    let mut ras = ras0.clone();
    let (nx, ny) = monitor.dims();
    let mut prev_ids = vec![0u32; nx * ny];
    let mut prev_map: HashMap<u32, (PieceMetrics, usize)> = HashMap::new();
    let mut next_id = 1u32;
    let mut slivers = HashSet::<u32>::new();
    let mut singularities = HashSet::<u32>::new();
    let mut max_wrap = 0.0f64;
    let mut min_attach = f64::INFINITY;
    let mut min_thick = f64::INFINITY;
    let mut max_imbalance = 0.0f64;
    let mut checkpoints = 0usize;

    let mut update = |ras_ref: &Raster, stretch: usize| {
        checkpoints += 1;
        let (labels, rows) = monitor.describe_raster(ras_ref);
        let mut cur_ids = vec![0u32; nx * ny];
        let mut cur_map = HashMap::new();
        let mut matched = HashSet::new();
        let mut overlap_counts: HashMap<u32, usize> = HashMap::new();

        for row in rows {
            max_wrap = max_wrap.max(row.wrap_deg);
            min_attach = min_attach.min(row.attachment_mm);
            min_thick = min_thick.min(row.thickness_mm);

            overlap_counts.clear();
            let (bx0, by0, bx1, by1) = row.grid_bbox;
            for gy in by0..=by1 {
                let r0 = gy * nx;
                for gx in bx0..=bx1 {
                    let gi = r0 + gx;
                    if labels[gi] == row.label {
                        let pid = prev_ids[gi];
                        if pid != 0 {
                            *overlap_counts.entry(pid).or_insert(0) += 1;
                        }
                    }
                }
            }
            let old_id = overlap_counts.iter().max_by_key(|&(_, &c)| c).map_or(0, |(&id, _)| id);
            let id = if let Some((old, old_stretch)) = prev_map.get(&old_id) {
                matched.insert(old_id);
                let final_stretch = *old_stretch == stretch;
                if old.thin && !old.backed && !final_stretch && row.area_mm2 < old.area_mm2 - h * h {
                    slivers.insert(old_id);
                }
                if cur_map.contains_key(&old_id) {
                    let nid = next_id;
                    next_id += 1;
                    nid
                } else {
                    old_id
                }
            } else {
                let nid = next_id;
                next_id += 1;
                nid
            };
            for gy in by0..=by1 {
                let r0 = gy * nx;
                for gx in bx0..=bx1 {
                    let gi = r0 + gx;
                    if labels[gi] == row.label {
                        cur_ids[gi] = id;
                    }
                }
            }
            cur_map.insert(id, (row, stretch));
        }

        for (&pid, (old, _)) in &prev_map {
            if !matched.contains(&pid) && old.wrap_deg > policy.wrap_trigger_deg && old.attachment_mm < 2.0 * h {
                singularities.insert(pid);
            }
        }
        for feat in thin_features {
            let (pos, neg) = side_backing_thickness(ras_ref, feat);
            let thr = policy.threshold(height_mm, diameter, Some(feat.span_mm));
            if pos.min(neg) < 2.0 * thr {
                max_imbalance = max_imbalance.max((pos - neg).abs());
            }
        }
        prev_ids = cur_ids;
        prev_map = cur_map;
    };

    update(&ras, 0);
    for (stretch_idx, pass) in passes.iter().enumerate() {
        let stretch = stretch_idx + 1;
        let mut acc = 0.0;
        let mut changed = false;
        for w in pass.windows(2) {
            let (a, b) = (w[0], w[1]);
            let d = dist(a, b);
            if d < 1e-9 {
                continue;
            }
            let n = ((d / h).ceil() as usize).clamp(1, 4096);
            let mut prev_pt = a;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let q = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let before = ras.standing();
                ras.cut(prev_pt, q, tool_radius);
                if ras.standing() < before {
                    changed = true;
                }
                acc += dist(prev_pt, q);
                prev_pt = q;
                if acc >= step_dist && changed {
                    update(&ras, stretch);
                    acc = 0.0;
                    changed = false;
                }
            }
        }
        if changed {
            update(&ras, stretch);
        }
    }

    let unresolved_unsafe_pieces = prev_map.values().filter(|(r, _)| r.thin && !r.backed).count();
    let sliver_events = slivers.len();
    let singularity_events = singularities.len();
    AuditSummary {
        sliver_events,
        singularity_events,
        unresolved_unsafe_pieces,
        peel_events: sliver_events + singularity_events + unresolved_unsafe_pieces,
        max_wrap_deg: max_wrap,
        min_attachment_mm: if min_attach.is_finite() { min_attach } else { 0.0 },
        min_thickness_mm: if min_thick.is_finite() { min_thick } else { 0.0 },
        checkpoints,
        max_side_imbalance_mm: max_imbalance,
    }
}

/// Measure remaining uncut stock thickness (mm) immediately adjacent to the
/// `+normal` and `-normal` faces of a thin protected feature, averaged over
/// three stations (20%, 50%, 80% of span) along the feature axis.
fn side_backing_thickness(ras: &Raster, feat: &ThinFeature) -> (f64, f64) {
    let half_t = 0.5 * feat.thickness_mm;
    let max_probe = (2.0 * feat.height_mm).max(20.0);
    let step = ras.h;
    let stations = [-0.3 * feat.span_mm, 0.0, 0.3 * feat.span_mm];
    let probe_side = |sign: f64| -> f64 {
        let mut sum = 0.0;
        for &s in &stations {
            let base = Point2::new(feat.centroid.x + s * feat.axis.x, feat.centroid.y + s * feat.axis.y);
            let mut thickness = 0.0;
            let mut started = false;
            let mut d = half_t;
            while d <= half_t + max_probe {
                let p = Point2::new(base.x + sign * d * feat.normal.x, base.y + sign * d * feat.normal.y);
                if ras.mat(p) {
                    started = true;
                    thickness += step;
                } else if started {
                    break;
                }
                d += step;
            }
            sum += thickness;
        }
        sum / stations.len() as f64
    };
    (probe_side(1.0), probe_side(-1.0))
}
