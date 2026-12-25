//! Separable 2D Euclidean distance transform, binary morphology, 4-connected
//! component labeling, and Zhang-Suen medial-ridge thickness extraction.
//!
//! Provenance: Felzenszwalb & Huttenlocher (2012, Theory of Computing 8) for
//! exact O(N) 2D EDT; Zhang & Suen (1984, CACM 27) for 8-connected skeleton
//! thinning. No vendor material consulted.

/// 1D squared Euclidean distance transform (Felzenszwalb & Huttenlocher 2012).
fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let fq = f[q];
        if fq >= 1e29 {
            continue;
        }
        loop {
            let r = v[k];
            let s = ((fq + (q * q) as f64) - (f[r] + (r * r) as f64)) / (2.0 * (q as f64 - r as f64));
            if s <= z[k] {
                if k == 0 {
                    v[0] = q;
                    z[1] = f64::INFINITY;
                    break;
                }
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
    }
    let mut k = 0usize;
    for (q, dst) in out.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let r = v[k];
        let dq = q as f64 - r as f64;
        *dst = dq * dq + f[r];
    }
}

/// Exact 2D Euclidean distance transform (mm) on an `nx x ny` mask of cell size `h`,
/// giving the distance from every `true` cell to the nearest `false` cell.
/// When `pad_false` is `true`, cells outside the grid are treated as `false`
/// (1-cell virtual border so boundary cells have distance `h`).
pub(super) fn edt_2d(mask: &[bool], nx: usize, ny: usize, h: f64, pad_false: bool) -> Vec<f64> {
    if nx == 0 || ny == 0 {
        return Vec::new();
    }
    let big = 1e30f64;
    let (px, py) = if pad_false { (nx + 2, ny + 2) } else { (nx, ny) };
    let mut g = vec![big; px * py];
    if pad_false {
        for iy in 0..py {
            for ix in 0..px {
                let inside = ix >= 1 && ix <= nx && iy >= 1 && iy <= ny && mask[(ix - 1) + (iy - 1) * nx];
                if !inside {
                    g[ix + iy * px] = 0.0;
                }
            }
        }
    } else {
        for i in 0..nx * ny {
            if !mask[i] {
                g[i] = 0.0;
            }
        }
    }
    let max_dim = px.max(py);
    let mut f_buf = vec![0.0; max_dim];
    let mut o_buf = vec![0.0; max_dim];
    let mut v_buf = vec![0usize; max_dim];
    let mut z_buf = vec![0.0; max_dim + 1];

    for iy in 0..py {
        let row = iy * px;
        f_buf[..px].copy_from_slice(&g[row..row + px]);
        edt_1d(&f_buf[..px], &mut o_buf[..px], &mut v_buf[..px], &mut z_buf[..=px]);
        g[row..row + px].copy_from_slice(&o_buf[..px]);
    }
    for ix in 0..px {
        for iy in 0..py {
            f_buf[iy] = g[ix + iy * px];
        }
        edt_1d(&f_buf[..py], &mut o_buf[..py], &mut v_buf[..py], &mut z_buf[..=py]);
        for iy in 0..py {
            g[ix + iy * px] = o_buf[iy];
        }
    }

    let mut res = vec![0.0; nx * ny];
    if pad_false {
        for iy in 0..ny {
            for ix in 0..nx {
                let d2 = g[(ix + 1) + (iy + 1) * px];
                res[ix + iy * nx] = if d2 < 0.5 * big { d2.sqrt() * h } else { 0.0 };
            }
        }
    } else {
        for i in 0..nx * ny {
            let d2 = g[i];
            res[i] = if d2 < 0.5 * big { d2.sqrt() * h } else { f64::INFINITY };
        }
    }
    res
}

/// Center-cell downsample of a cropped boolean window `[crop_x0..crop_x0+cnx*stride)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn downsample_center_crop(
    src: &[bool],
    src_nx: usize,
    src_ny: usize,
    crop_x0: usize,
    crop_y0: usize,
    cnx: usize,
    cny: usize,
    stride: usize,
) -> Vec<bool> {
    let mut out = vec![false; cnx * cny];
    let half = stride / 2;
    for cy in 0..cny {
        let sy = (crop_y0 + cy * stride + half).min(src_ny.saturating_sub(1));
        let srow = sy * src_nx;
        let crow = cy * cnx;
        for cx in 0..cnx {
            let sx = (crop_x0 + cx * stride + half).min(src_nx.saturating_sub(1));
            out[crow + cx] = src[srow + sx];
        }
    }
    out
}

/// 4-connected binary erosion.
pub(super) fn erode_4(mask: &[bool], nx: usize, ny: usize) -> Vec<bool> {
    let mut out = vec![false; nx * ny];
    for iy in 1..ny.saturating_sub(1) {
        let row = iy * nx;
        for ix in 1..nx.saturating_sub(1) {
            let i = row + ix;
            out[i] = mask[i] && mask[i - 1] && mask[i + 1] && mask[i - nx] && mask[i + nx];
        }
    }
    out
}

/// 4-connected binary dilation.
pub(super) fn dilate_4(mask: &[bool], nx: usize, ny: usize) -> Vec<bool> {
    let mut out = mask.to_vec();
    for iy in 0..ny {
        let row = iy * nx;
        for ix in 0..nx {
            let i = row + ix;
            if mask[i] {
                if ix > 0 {
                    out[i - 1] = true;
                }
                if ix + 1 < nx {
                    out[i + 1] = true;
                }
                if iy > 0 {
                    out[i - nx] = true;
                }
                if iy + 1 < ny {
                    out[i + nx] = true;
                }
            }
        }
    }
    out
}

pub(super) type LabelResult = (Vec<u32>, Vec<(usize, usize, usize, usize, usize)>);

/// 4-connected component labeling: `(labels, bboxes)` with `(x0, y0, x1, y1, count)`.
pub(super) fn label_4(mask: &[bool], nx: usize, ny: usize) -> LabelResult {
    let mut labels = vec![0u32; nx * ny];
    let mut bboxes = Vec::new();
    let mut stack = Vec::new();
    let mut next_label = 0u32;
    for iy in 0..ny {
        for ix in 0..nx {
            let idx = ix + iy * nx;
            if !mask[idx] || labels[idx] != 0 {
                continue;
            }
            next_label += 1;
            labels[idx] = next_label;
            stack.push((ix, iy));
            let (mut x0, mut y0, mut x1, mut y1, mut cnt) = (ix, iy, ix, iy, 0usize);
            while let Some((cx, cy)) = stack.pop() {
                cnt += 1;
                x0 = x0.min(cx);
                y0 = y0.min(cy);
                x1 = x1.max(cx);
                y1 = y1.max(cy);
                let neighbors = [
                    (cx > 0).then(|| (cx - 1, cy)),
                    (cx + 1 < nx).then(|| (cx + 1, cy)),
                    (cy > 0).then(|| (cx, cy - 1)),
                    (cy + 1 < ny).then(|| (cx, cy + 1)),
                ];
                for n in neighbors.into_iter().flatten() {
                    let ni = n.0 + n.1 * nx;
                    if mask[ni] && labels[ni] == 0 {
                        labels[ni] = next_label;
                        stack.push(n);
                    }
                }
            }
            bboxes.push((x0, y0, x1, y1, cnt));
        }
    }
    (labels, bboxes)
}

/// Zhang-Suen thinning of a local distance ridge bitmap `(w x ht)`.
fn thin_ridges(mask: &[bool], w: usize, ht: usize) -> Vec<bool> {
    let (pw, ph) = (w + 2, ht + 2);
    let mut cur = vec![false; pw * ph];
    for y in 0..ht {
        for x in 0..w {
            cur[(x + 1) + (y + 1) * pw] = mask[x + y * w];
        }
    }
    let mut to_remove = Vec::new();
    for _ in 0..12 {
        let mut changed = false;
        for phase in 0..2 {
            to_remove.clear();
            for y in 1..=ht {
                for x in 1..=w {
                    let idx = x + y * pw;
                    if !cur[idx] {
                        continue;
                    }
                    let n = [
                        cur[idx + pw],
                        cur[idx + pw - 1],
                        cur[idx - 1],
                        cur[idx - pw - 1],
                        cur[idx - pw],
                        cur[idx - pw + 1],
                        cur[idx + 1],
                        cur[idx + pw + 1],
                    ];
                    let count: u8 = n.iter().map(|&b| u8::from(b)).sum();
                    if !(2..=6).contains(&count) {
                        continue;
                    }
                    let mut transitions = 0u8;
                    for i in 0..8 {
                        if !n[i] && n[(i + 1) % 8] {
                            transitions += 1;
                        }
                    }
                    if transitions != 1 {
                        continue;
                    }
                    let prod_ok = if phase == 0 {
                        !(n[0] && n[2] && n[4]) && !(n[2] && n[4] && n[6])
                    } else {
                        !(n[0] && n[2] && n[6]) && !(n[0] && n[4] && n[6])
                    };
                    if prod_ok {
                        to_remove.push(idx);
                    }
                }
            }
            if !to_remove.is_empty() {
                for &idx in &to_remove {
                    cur[idx] = false;
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut out = vec![false; w * ht];
    for y in 0..ht {
        for x in 0..w {
            out[x + y * w] = cur[(x + 1) + (y + 1) * pw];
        }
    }
    out
}

/// Pruned medial ridge bitmap and minimum ridge thickness (mm) from a
/// component's EDT `distance` (`w x ht`). Endpoints are pruned by
/// `ceil(diameter / (2 * h))` steps so convex corners are never misclassified
/// as thin ribs.
pub(super) fn pruned_medial_ridge(distance: &[f64], w: usize, ht: usize, diameter: f64, h: f64) -> (Vec<bool>, f64) {
    let mut ridge = vec![false; w * ht];
    let mut max_d = 0.0f64;
    for y in 0..ht {
        for x in 0..w {
            let i = x + y * w;
            let d = distance[i];
            if d <= 0.0 {
                continue;
            }
            max_d = max_d.max(d);
            let left = if x > 0 { distance[i - 1] } else { 0.0 };
            let right = if x + 1 < w { distance[i + 1] } else { 0.0 };
            let up = if y > 0 { distance[i - w] } else { 0.0 };
            let down = if y + 1 < ht { distance[i + w] } else { 0.0 };
            let rx = d >= left && d >= right && (d > left || d > right);
            let ry = d >= up && d >= down && (d > up || d > down);
            ridge[i] = rx || ry;
        }
    }
    let mut ridge = thin_ridges(&ridge, w, ht);
    let prune_steps = ((diameter / (2.0 * h)).ceil() as usize).min(256);
    let mut ends = Vec::new();
    for _ in 0..prune_steps {
        ends.clear();
        for y in 0..ht {
            for x in 0..w {
                let i = x + y * w;
                if !ridge[i] {
                    continue;
                }
                let mut nb = 0u8;
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < ht && ridge[nx as usize + ny as usize * w] {
                            nb += 1;
                        }
                    }
                }
                if nb <= 1 {
                    ends.push(i);
                }
            }
        }
        if ends.is_empty() {
            break;
        }
        for &i in &ends {
            ridge[i] = false;
        }
    }
    let mut min_ridge = f64::INFINITY;
    for (i, &on) in ridge.iter().enumerate() {
        if on && distance[i] < min_ridge {
            min_ridge = distance[i];
        }
    }
    let d_eff = if min_ridge.is_finite() { min_ridge } else { max_d };
    (ridge, h.max(2.0 * d_eff - h))
}
