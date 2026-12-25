//! Localized thin-feature detection (`detect_thin_features`) and
//! diameter-supported half-moon fallback (`support_cap`).
//!
//! Provenance: clean-room 2D medial-axis geometry (Held 1991; Felzenszwalb &
//! Huttenlocher 2012) plus our half-moon support-cap rule ported from our
//! earlier open-source prototype. No vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;

use super::super::front::dist;
use super::super::raster::Raster;
use super::grid::{edt_2d, label_4, pruned_medial_ridge};
use super::policy::{SupportCap, ThinFeature, ThinWallPolicy};

/// Maximum grid cells rasterized during initial thin-feature screening.
const MAX_DETECT_CELLS: f64 = 250_000.0;

/// Build a diameter-supported half-disc attached to `protected` covering `threatened_centroid`.
/// Returns `None` if fewer than 95% of the half-disc fits in uncut stock or
/// its wall attachment is shorter than `1.8 * radius`.
pub(crate) fn support_cap(
    actual: &Region,
    protected: &Region,
    threatened_centroid: Point2,
    radius: f64,
    tol: f64,
) -> Result<Option<SupportCap>, GenError> {
    if actual.is_empty() || protected.is_empty() || !(radius.is_finite() && radius > 0.0) {
        return Ok(None);
    }
    let center = nearest_on_boundary(protected, threatened_centroid);
    let (dx, dy) = (threatened_centroid.x - center.x, threatened_centroid.y - center.y);
    if dx.hypot(dy) < tol.max(1e-6) {
        return Ok(None);
    }
    let dir = dy.atan2(dx) - std::f64::consts::FRAC_PI_2;
    let n = 64usize;
    let pts: Vec<Point2> = (0..=n)
        .map(|i| {
            let a = dir + std::f64::consts::PI * i as f64 / n as f64;
            Point2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    let cap_loop = Loop::new(pts.clone())?;
    let cap = Region::new(vec![cap_loop])?;
    let cap_area = cap.area();
    if cap_area <= 1e-9 {
        return Ok(None);
    }
    let available = actual.difference(protected)?;
    let retained = cap.intersect(&available)?;
    if retained.area() < 0.95 * cap_area {
        return Ok(None);
    }
    let wall_band = protected.offset(tol.max(0.05))?;
    let mut attachment = 0.0;
    for l in retained.loops() {
        let lp = l.points();
        let m = lp.len();
        for i in 0..m {
            let (a, b) = (lp[i], lp[(i + 1) % m]);
            let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
            if wall_band.contains(mid) {
                attachment += dist(a, b);
            }
        }
    }
    if attachment < 1.8 * radius {
        return Ok(None);
    }
    Ok(Some(SupportCap { shape: retained, center, radius_mm: radius, attachment_mm: attachment, wrap_arc: pts }))
}

fn nearest_on_boundary(region: &Region, p: Point2) -> Point2 {
    let mut best = p;
    let mut best_d2 = f64::INFINITY;
    for l in region.loops() {
        let pts = l.points();
        let n = pts.len();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (vx, vy) = (b.x - a.x, b.y - a.y);
            let len2 = vx * vx + vy * vy;
            let t = if len2 > 1e-18 { (((p.x - a.x) * vx + (p.y - a.y) * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let q = Point2::new(a.x + vx * t, a.y + vy * t);
            let d2 = (p.x - q.x).powi(2) + (p.y - q.y).powi(2);
            if d2 < best_d2 {
                best_d2 = d2;
                best = q;
            }
        }
    }
    best
}

/// Detect thin protected features (ribs, narrow islands, webs, attached peninsulas)
/// using a bounded-resolution EDT and pruned medial ridge. Each detected feature
/// is localized to its thin ridge cells so an attached thin tab on a thick body
/// does not inherit the thick parent's bounding box.
pub(crate) fn detect_thin_features(
    part: &Region,
    height_mm: f64,
    diameter_mm: f64,
    base_h: f64,
    policy: &ThinWallPolicy,
) -> Result<Vec<ThinFeature>, GenError> {
    if part.is_empty() || !(base_h > 0.0 && diameter_mm > 0.0 && height_mm > 0.0) {
        return Ok(Vec::new());
    }
    let h_cap = part.bounds().map_or(base_h, |(lo, hi)| {
        let area = ((hi.x - lo.x).abs() + 4.0 * base_h) * ((hi.y - lo.y).abs() + 4.0 * base_h);
        (area / MAX_DETECT_CELLS).sqrt().max(base_h)
    });
    let ras = Raster::from_region(part, h_cap, 2.0 * h_cap)?;
    let (nx, ny) = ras.dims();
    let (x0, y0) = ras.origin();
    let h = ras.h;
    let (labels, bboxes) = label_4(ras.cells(), nx, ny);
    let mut out = Vec::new();
    for (idx, &(bx0, by0, bx1, by1, cnt)) in bboxes.iter().enumerate() {
        if cnt < 4 {
            continue;
        }
        let lbl = (idx + 1) as u32;
        let (lw, lh) = (bx1 - bx0 + 1, by1 - by0 + 1);
        let mut local = vec![false; lw * lh];
        for ly in 0..lh {
            let gy = by0 + ly;
            for lx in 0..lw {
                if labels[(bx0 + lx) + gy * nx] == lbl {
                    local[lx + ly * lw] = true;
                }
            }
        }
        let distance = edt_2d(&local, lw, lh, h, true);
        let (ridge, thickness_mm) = pruned_medial_ridge(&distance, lw, lh, diameter_mm, h);
        let screen_thr = policy.feature_threshold(height_mm, diameter_mm, None);
        let mut thin_cells: Vec<(usize, usize)> = Vec::new();
        for ly in 0..lh {
            for lx in 0..lw {
                let i = lx + ly * lw;
                if ridge[i] && h.max(2.0 * distance[i] - h) < screen_thr + h {
                    thin_cells.push((lx, ly));
                }
            }
        }
        let sample_cells: Vec<(usize, usize)> = if thin_cells.len() >= 3 {
            thin_cells
        } else {
            let mut all = Vec::with_capacity(cnt);
            for ly in 0..lh {
                for lx in 0..lw {
                    if local[lx + ly * lw] {
                        all.push((lx, ly));
                    }
                }
            }
            all
        };
        let n_samp = sample_cells.len().max(1) as f64;
        let (sx, sy) = sample_cells.iter().fold((0.0, 0.0), |(ax, ay), &(lx, ly)| (ax + lx as f64, ay + ly as f64));
        let (cx, cy) = (sx / n_samp, sy / n_samp);
        let (mut cxx, mut cxy, mut cyy) = (0.0f64, 0.0f64, 0.0f64);
        let (mut fx0, mut fy0, mut fx1, mut fy1) = (lw, lh, 0usize, 0usize);
        for &(lx, ly) in &sample_cells {
            let (dx, dy) = (lx as f64 - cx, ly as f64 - cy);
            cxx += dx * dx;
            cxy += dx * dy;
            cyy += dy * dy;
            fx0 = fx0.min(lx);
            fy0 = fy0.min(ly);
            fx1 = fx1.max(lx);
            fy1 = fy1.max(ly);
        }
        let theta = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
        let axis = Point2::new(theta.cos(), theta.sin());
        let normal = Point2::new(-axis.y, axis.x);
        let (mut p_min, mut p_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(lx, ly) in &sample_cells {
            let proj = (lx as f64 - cx) * axis.x + (ly as f64 - cy) * axis.y;
            p_min = p_min.min(proj);
            p_max = p_max.max(proj);
        }
        let span_mm = ((p_max - p_min) + 1.0) * h;
        let is_thin = thickness_mm < policy.feature_threshold(height_mm, diameter_mm, Some(span_mm));
        let compliance = policy.modulus_gpa.map(|e| ThinWallPolicy::cantilever_compliance_um_per_n(height_mm, thickness_mm, span_mm, e));
        let band = policy.recommended_band_height_mm(height_mm, thickness_mm, span_mm);
        if is_thin || band.is_some() {
            let half_t = (0.5 * thickness_mm).max(h);
            out.push(ThinFeature {
                thickness_mm,
                span_mm,
                height_mm,
                centroid: Point2::new(x0 + (bx0 as f64 + cx + 0.5) * h, y0 + (by0 as f64 + cy + 0.5) * h),
                axis,
                normal,
                bounds: (
                    Point2::new(x0 + (bx0 + fx0) as f64 * h - half_t, y0 + (by0 + fy0) as f64 * h - half_t),
                    Point2::new(x0 + (bx0 + fx1 + 1) as f64 * h + half_t, y0 + (by0 + fy1 + 1) as f64 * h + half_t),
                ),
                compliance_um_per_n: compliance,
                recommended_band_mm: band,
            });
        }
    }
    Ok(out)
}
