//! Prospective standing-material wall/wrap/attachment monitor (`WallMap`).
//!
//! Operates directly on CamCraft's stock raster so the planner and audit see
//! the exact same standing pieces, wall-backing reach, and wrap angles.
//!
//! Provenance: clean-room 2D medial-axis geometry (Held 1991; Felzenszwalb &
//! Huttenlocher 2012) plus our 185-degree wrap rule ported from our earlier
//! open-source prototype. No vendor material consulted.

use crate::geo2d::Point2;

use super::super::raster::Raster;
use super::grid::{dilate_4, downsample_center_crop, edt_2d, erode_4, label_4, pruned_medial_ridge};
use super::policy::{PieceMetrics, ThinWallPolicy};

/// Wall-thickness and attachment monitor operating directly on CamCraft's stock grid.
pub(crate) struct WallMap {
    x0: f64,
    y0: f64,
    h: f64,
    nx: usize,
    ny: usize,
    stride: usize,
    src_nx: usize,
    src_ny: usize,
    crop_x0: usize,
    crop_y0: usize,
    height_mm: f64,
    diameter_mm: f64,
    policy: ThinWallPolicy,
    initial_mask: Vec<bool>,
    protected_mask: Vec<bool>,
    contact_faces: Vec<u8>,
    backing_reach: Option<Vec<f64>>,
}

impl WallMap {
    /// Build a wall monitor from `ras0`, exposed axial height `height_mm`, tool
    /// diameter `diameter_mm`, and `policy`.
    pub(crate) fn from_raster(ras0: &Raster, height_mm: f64, diameter_mm: f64, policy: ThinWallPolicy) -> Self {
        let (src_nx, src_ny) = ras0.dims();
        let (rx0, ry0) = ras0.origin();
        let target_h = if diameter_mm < 10.0 { 0.20 } else { 0.40 };
        let stride = ((target_h / ras0.h).floor() as usize).max(1);
        let cells = ras0.cells();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (src_nx, src_ny, 0usize, 0usize);
        for sy in 0..src_ny {
            let row = sy * src_nx;
            for sx in 0..src_nx {
                if cells[row + sx] {
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                }
            }
        }
        let pad = ((policy.threshold(height_mm, diameter_mm, None) * 2.0 / ras0.h).ceil() as usize).max(6 * stride);
        let (crop_x0, crop_y0, cnx, cny) = if min_x <= max_x && min_y <= max_y {
            let cx0 = min_x.saturating_sub(pad);
            let cy0 = min_y.saturating_sub(pad);
            let cx1 = (max_x + pad).min(src_nx.saturating_sub(1));
            let cy1 = (max_y + pad).min(src_ny.saturating_sub(1));
            (cx0, cy0, (cx1 - cx0 + 1).div_ceil(stride), (cy1 - cy0 + 1).div_ceil(stride))
        } else {
            (0, 0, src_nx.div_ceil(stride), src_ny.div_ceil(stride))
        };
        let h = ras0.h * stride as f64;
        let x0 = rx0 + crop_x0 as f64 * ras0.h;
        let y0 = ry0 + crop_y0 as f64 * ras0.h;
        let initial_mask = downsample_center_crop(cells, src_nx, src_ny, crop_x0, crop_y0, cnx, cny, stride);
        let protected_mask = downsample_center_crop(ras0.wall_mask(), src_nx, src_ny, crop_x0, crop_y0, cnx, cny, stride);
        let mut wall = Self::from_masks(x0, y0, h, cnx, cny, height_mm, diameter_mm, policy, initial_mask, protected_mask);
        wall.stride = stride;
        wall.src_nx = src_nx;
        wall.src_ny = src_ny;
        wall.crop_x0 = crop_x0;
        wall.crop_y0 = crop_y0;
        wall
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_masks(
        x0: f64,
        y0: f64,
        h: f64,
        nx: usize,
        ny: usize,
        height_mm: f64,
        diameter_mm: f64,
        policy: ThinWallPolicy,
        initial_mask: Vec<bool>,
        protected_mask: Vec<bool>,
    ) -> Self {
        let mut contact_faces = vec![0u8; nx * ny];
        for iy in 0..ny {
            let row = iy * nx;
            for ix in 0..nx {
                let i = row + ix;
                let mut c = 0u8;
                if ix > 0 && protected_mask[i - 1] {
                    c += 1;
                }
                if ix + 1 < nx && protected_mask[i + 1] {
                    c += 1;
                }
                if iy > 0 && protected_mask[i - nx] {
                    c += 1;
                }
                if iy + 1 < ny && protected_mask[i + nx] {
                    c += 1;
                }
                contact_faces[i] = c;
            }
        }
        // Morphological opening of `protected_mask`: erode past `0.5 * thr + h`
        // to exclude thin ribs/peninsulas, then restore thick-wall surfaces
        // inside `protected_mask` so `backing_reach` measures from the actual
        // thick-wall face rather than buried inside the solid body.
        let backing_mask = erode_4(&erode_4(&protected_mask, nx, ny), nx, ny);
        let backing_depth = edt_2d(&backing_mask, nx, ny, h, true);
        let thr = policy.threshold(height_mm, diameter_mm, None);
        let stable: Vec<bool> = backing_depth.iter().map(|&d| d > 0.5 * thr + h).collect();
        let backing_reach = if stable.iter().any(|&s| s) {
            let inv_stable: Vec<bool> = stable.iter().map(|&s| !s).collect();
            let dist_stable = edt_2d(&inv_stable, nx, ny, h, false);
            let restore_r = 0.5 * thr + 3.0 * h;
            let thick_wall: Vec<bool> = (0..nx * ny)
                .map(|i| protected_mask[i] && dist_stable[i] <= restore_r)
                .collect();
            let inv_thick: Vec<bool> = thick_wall.iter().map(|&s| !s).collect();
            Some(edt_2d(&inv_thick, nx, ny, h, false))
        } else {
            None
        };
        Self {
            x0,
            y0,
            h,
            nx,
            ny,
            stride: 1,
            src_nx: nx,
            src_ny: ny,
            crop_x0: 0,
            crop_y0: 0,
            height_mm,
            diameter_mm,
            policy,
            initial_mask,
            protected_mask,
            contact_faces,
            backing_reach,
        }
    }

    pub(crate) fn describe_raster(&self, ras: &Raster) -> (Vec<u32>, Vec<PieceMetrics>) {
        if self.stride <= 1 && self.crop_x0 == 0 && self.crop_y0 == 0 && ras.dims() == (self.nx, self.ny) {
            return self.describe_mask(ras.cells());
        }
        let mask = downsample_center_crop(
            ras.cells(),
            self.src_nx,
            self.src_ny,
            self.crop_x0,
            self.crop_y0,
            self.nx,
            self.ny,
            self.stride,
        );
        self.describe_mask(&mask)
    }

    pub(crate) fn describe_mask(&self, mask: &[bool]) -> (Vec<u32>, Vec<PieceMetrics>) {
        let (nx, ny, h) = (self.nx, self.ny, self.h);
        let n = nx * ny;
        let mut excess = vec![false; n];
        let mut cleared = vec![false; n];
        for i in 0..n {
            let prot = self.protected_mask[i];
            excess[i] = mask[i] && !prot;
            cleared[i] = self.initial_mask[i] && !mask[i] && !prot;
        }
        let (labels, bboxes) = label_4(&excess, nx, ny);
        let cut_neighbors = dilate_4(&cleared, nx, ny);
        let eroded_excess = erode_4(&excess, nx, ny);
        let thr = self.policy.threshold(self.height_mm, self.diameter_mm, None);

        let mut rows = Vec::with_capacity(bboxes.len());
        for (idx, &(bx0, by0, bx1, by1, cnt)) in bboxes.iter().enumerate() {
            if cnt < 4 {
                continue;
            }
            let lbl = (idx + 1) as u32;
            let (lw, lh) = (bx1 - bx0 + 1, by1 - by0 + 1);
            let mut local = vec![false; lw * lh];
            let (mut sx, mut sy, mut attach_faces) = (0.0f64, 0.0f64, 0usize);
            for ly in 0..lh {
                let gy = by0 + ly;
                let grow = gy * nx;
                let lrow = ly * lw;
                for lx in 0..lw {
                    let gi = grow + (bx0 + lx);
                    if labels[gi] == lbl {
                        local[lrow + lx] = true;
                        sx += lx as f64;
                        sy += ly as f64;
                        attach_faces += usize::from(self.contact_faces[gi]);
                    }
                }
            }
            let distance = edt_2d(&local, lw, lh, h, true);
            // Separate sustained thin peninsulas/necks (`span >= 0.5 * D` outside the
            // thick core) from sharp 90-degree corner tips of a single thick blank.
            let max_d = distance.iter().copied().fold(0.0f64, f64::max);
            let mut core_only_thick = false;
            let mut cached_far: Option<Vec<bool>> = None;
            if thr > h && 2.0 * max_d - h > thr {
                let core_mask: Vec<bool> = distance.iter().map(|&d| d > 0.5 * thr + 0.5 * h).collect();
                let (_, core_boxes) = label_4(&core_mask, lw, lh);
                if !core_boxes.is_empty() {
                    let inv_core: Vec<bool> = core_mask.iter().map(|&c| !c).collect();
                    let core_dist = edt_2d(&inv_core, lw, lh, h, false);
                    let mut far: Vec<bool> = (0..lw * lh)
                        .map(|i| local[i] && core_dist[i] > 0.5 * thr + 2.0 * h)
                        .collect();
                    let (f_labels, far_boxes) = label_4(&far, lw, lh);
                    let mut sustained = false;
                    for (fi, &(fx0, fy0, fx1, fy1, _)) in far_boxes.iter().enumerate() {
                        let span = ((fx1 - fx0 + 1).max(fy1 - fy0 + 1)) as f64 * h;
                        if span >= 0.5 * self.diameter_mm {
                            sustained = true;
                        } else {
                            let fl = (fi + 1) as u32;
                            for fy in fy0..=fy1 {
                                for fx in fx0..=fx1 {
                                    let li = fx + fy * lw;
                                    if f_labels[li] == fl {
                                        far[li] = false;
                                    }
                                }
                            }
                        }
                    }
                    if core_boxes.len() == 1 && !sustained {
                        core_only_thick = true;
                    }
                    cached_far = Some(far);
                }
            }
            let thickness_mm = if core_only_thick {
                (thr + h).max(2.0 * max_d - h)
            } else {
                pruned_medial_ridge(&distance, lw, lh, self.diameter_mm, h).1
            };
            let is_thin = thickness_mm < thr;

            let (cx, cy) = (sx / cnt as f64, sy / cnt as f64);
            let mut angles = Vec::new();
            for ly in 0..lh {
                let gy = by0 + ly;
                let grow = gy * nx;
                for lx in 0..lw {
                    let gi = grow + bx0 + lx;
                    if labels[gi] == lbl && !eroded_excess[gi] && cut_neighbors[gi] {
                        angles.push((ly as f64 - cy).atan2(lx as f64 - cx).rem_euclid(std::f64::consts::TAU));
                    }
                }
            }
            let wrap_deg = if angles.len() > 1 {
                angles.sort_by(f64::total_cmp);
                let mut max_gap = angles[0] + std::f64::consts::TAU - angles[angles.len() - 1];
                for w in angles.windows(2) {
                    max_gap = max_gap.max(w[1] - w[0]);
                }
                (std::f64::consts::TAU - max_gap).to_degrees().clamp(0.0, 360.0)
            } else {
                0.0
            };

            let attachment_mm = attach_faces as f64 * h;
            let backed = if core_only_thick || !is_thin {
                true
            } else {
                let needs_backing = cached_far.unwrap_or_else(|| local.clone());
                let max_reach = self.backing_reach.as_ref().map(|reach| {
                    let mut mr = 0.0f64;
                    for ly in 0..lh {
                        let gy = by0 + ly;
                        for lx in 0..lw {
                            if needs_backing[lx + ly * lw] {
                                mr = mr.max(reach[(bx0 + lx) + gy * nx]);
                            }
                        }
                    }
                    mr
                });
                max_reach.is_some_and(|mr| mr <= 0.5 * self.diameter_mm)
                    && attachment_mm >= (2.0 * h).max(2.0 * thickness_mm)
            };

            let centroid = Point2::new(self.x0 + (bx0 as f64 + cx + 0.5) * h, self.y0 + (by0 as f64 + cy + 0.5) * h);
            let bounds = (
                Point2::new(self.x0 + bx0 as f64 * h, self.y0 + by0 as f64 * h),
                Point2::new(self.x0 + (bx1 + 1) as f64 * h, self.y0 + (by1 + 1) as f64 * h),
            );
            rows.push(PieceMetrics {
                label: lbl,
                area_mm2: cnt as f64 * h * h,
                thickness_mm,
                height_mm: self.height_mm,
                wrap_deg,
                attachment_mm,
                thin: is_thin,
                backed,
                centroid,
                bounds,
                grid_bbox: (bx0, by0, bx1, by1),
            });
        }
        (labels, rows)
    }

    #[cfg(test)]
    pub(crate) fn dims(&self) -> (usize, usize) {
        (self.nx, self.ny)
    }
}
