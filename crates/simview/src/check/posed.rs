//! The body column of the stock check's probes along any tool axis (#5120): the ring disc of
//! the upright probe, turned square to the axis, and the column from the tip along the axis,
//! clipped to the stock box and read plane by plane.
//! Provenance: an orthonormal frame about a unit vector (textbook linear algebra) and the slab
//! method of ray and box clipping (Kay and Kajiya, SIGGRAPH 1986); the ring disc is the one
//! of the upright probe in `stock`.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;

pub type Vec3 = [f64; 3];

const X: Vec3 = [1.0, 0.0, 0.0];
const Y: Vec3 = [0.0, 1.0, 0.0];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: Vec3) -> Option<Vec3> {
    let n = dot(a, a).sqrt();
    (n.is_finite() && n > 0.0 && a.iter().all(|c| c.is_finite())).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// Whether the disc of radius `r` about `c`, in the plane of the unit vectors `u` and `v`,
/// holds material deeper than `thr`. Both the radial and arc spacing of the concentric rings
/// are at most one stock cell, including the outer rim. With `u` = X and `v` = Y it reads
/// the very points of the upright probe.
pub fn ring_disc(stock: &Stock, c: Point3, (u, v): (Vec3, Vec3), r: f64, thr: f64, reads: &mut usize) -> Result<bool, ()> {
    ring_scan(stock.cell(), r, reads, |a, b, _| {
        let p = Point3::new(c.x + a * u[0] + b * v[0], c.y + a * u[1] + b * v[1], c.z + a * u[2] + b * v[2]);
        let d = stock.distance(p);
        d.is_finite() && d < -thr
    })
}

/// Visit the points of a disc of radius `r`, the centre first and then ring by ring outward,
/// until `probe` answers true. It gets the point's offsets and its ring radius.
pub fn ring_scan(cell: f64, r: f64, reads: &mut usize, mut probe: impl FnMut(f64, f64, f64) -> bool) -> Result<bool, ()> {
    *reads = reads.checked_sub(1).ok_or(())?;
    if probe(0.0, 0.0, 0.0) {
        return Ok(true);
    }
    let radius_cells = r / cell;
    // The rings need at least π(r / cell)² reads, even before rounding
    // each ring's point count up. Refuse a large disc before iterating.
    if std::f64::consts::PI * radius_cells.powi(2) > *reads as f64 {
        return Err(());
    }
    let rings = radius_cells.ceil() as usize;
    for ring in 1..=rings {
        let radius = r * (ring as f64 / rings as f64);
        let points = (std::f64::consts::TAU * radius / cell).ceil() as usize;
        *reads = reads.checked_sub(points).ok_or(())?;
        for k in 0..points {
            let a = std::f64::consts::TAU * (k as f64 / points as f64);
            if probe(radius * a.cos(), radius * a.sin(), radius) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The least stock distance that the points of [`ring_disc`] read on the disc of radius `r`
/// about `c`: over the whole disc, and over its part within `core` of `c`. A distance that
/// is not a number reads as 0: on the surface, so neither clear of material nor deep in it.
pub fn ring_least(stock: &Stock, c: Point3, (u, v): (Vec3, Vec3), r: f64, core: f64, reads: &mut usize) -> Result<(f64, f64), ()> {
    let (mut all, mut inner) = (f64::INFINITY, f64::INFINITY);
    let mut read = |a: f64, b: f64, radius: f64| {
        let p = Point3::new(c.x + a * u[0] + b * v[0], c.y + a * u[1] + b * v[1], c.z + a * u[2] + b * v[2]);
        let d = stock.distance(p);
        let d = if d.is_nan() { 0.0 } else { d };
        all = all.min(d);
        if radius <= core {
            inner = inner.min(d);
        }
    };
    *reads = reads.checked_sub(1).ok_or(())?;
    read(0.0, 0.0, 0.0);
    let radius_cells = r / stock.cell();
    if !radius_cells.is_finite() || std::f64::consts::PI * radius_cells.powi(2) > *reads as f64 {
        return Err(());
    }
    let rings = radius_cells.ceil() as usize;
    for ring in 1..=rings {
        let radius = r * (ring as f64 / rings as f64);
        let points = (std::f64::consts::TAU * radius / stock.cell()).ceil() as usize;
        *reads = reads.checked_sub(points).ok_or(())?;
        for k in 0..points {
            let a = std::f64::consts::TAU * (k as f64 / points as f64);
            read(radius * a.cos(), radius * a.sin(), radius);
        }
    }
    Ok((all, inner))
}

/// A unit frame `(u, v)` square to the unit axis `w`, with `u × v = w`. For `w` = +Z it is
/// (X, Y): the upright disc.
#[must_use]
pub fn basis(w: Vec3) -> (Vec3, Vec3) {
    // Project the coordinate axis least along `w` into the plane square to it.
    let a = if w[0].abs() < 0.9 { X } else { Y };
    let k = dot(a, w);
    let u = unit([a[0] - k * w[0], a[1] - k * w[1], a[2] - k * w[2]]).unwrap_or(X);
    (u, cross(w, u))
}

/// The span `[t0, t1]` (within the given one) of the column `p + t w` over which a disc of
/// radius `r` square to the unit axis `w` can meet the box `lo..hi`, or `None`. Along a
/// coordinate axis `k` the disc reaches `r √(1 - w_k²)` from its centre, so each slab of the
/// box is widened by that much: the span is exact for an axis along X, Y or Z and wider than
/// the true one for another axis, never narrower.
#[must_use]
pub fn clip(lo: Vec3, hi: Vec3, p: Vec3, w: Vec3, r: f64, (mut t0, mut t1): (f64, f64)) -> Option<(f64, f64)> {
    for k in 0..3 {
        let e = r * (1.0 - w[k] * w[k]).max(0.0).sqrt();
        let (a, b) = (lo[k] - e, hi[k] + e);
        if w[k] == 0.0 {
            if p[k] < a || p[k] > b {
                return None;
            }
            continue;
        }
        let (ta, tb) = ((a - p[k]) / w[k], (b - p[k]) / w[k]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    (t0 <= t1).then_some((t0, t1))
}

/// The tool axis of one move and the stock box, for the column read.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    w: Vec3,
    uv: (Vec3, Vec3),
    lo: Vec3,
    hi: Vec3,
}

impl Column {
    /// The column along `axis` (made unit) in the stock box `[x0, y0, z0, x1, y1, z1]`, or
    /// `None` for an axis that is not a finite direction.
    #[must_use]
    pub fn new(axis: Vec3, stock_box: [f64; 6]) -> Option<Self> {
        let w = unit(axis)?;
        let [x0, y0, z0, x1, y1, z1] = stock_box;
        Some(Self { w, uv: basis(w), lo: [x0, y0, z0], hi: [x1, y1, z1] })
    }

    /// Whether the body of radius `r` on the column from `tip + from w` to `tip + to w`
    /// meets material deeper than `thr`. A cut along another axis can leave material past
    /// air on the column, so each plane of the column inside the box is read, at most one
    /// stock cell apart.
    pub fn in_material(&self, stock: &Stock, tip: Point3, (from, to): (f64, f64), r: f64, thr: f64, reads: &mut usize) -> Result<bool, ()> {
        let p = [tip.x, tip.y, tip.z];
        let Some((a, b)) = clip(self.lo, self.hi, p, self.w, r, (from, to)) else { return Ok(false) };
        let n = ((b - a) / stock.cell()).ceil();
        if !n.is_finite() || n > *reads as f64 {
            return Err(());
        }
        let n = n as usize;
        for j in 0..=n {
            let t = if n == 0 { a } else { a + (b - a) * (j as f64 / n as f64) };
            let c = Point3::new(p[0] + t * self.w[0], p[1] + t * self.w[1], p[2] + t * self.w[2]);
            if ring_disc(stock, c, self.uv, r, thr, reads)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// [`ring_least`] over the planes of the column that [`Column::in_material`] reads:
    /// the least distance over the whole body, and over its part within `core` of the axis.
    pub fn least(&self, stock: &Stock, tip: Point3, (from, to): (f64, f64), r: f64, core: f64, reads: &mut usize) -> Result<(f64, f64), ()> {
        let p = [tip.x, tip.y, tip.z];
        let mut out = (f64::INFINITY, f64::INFINITY);
        let Some((a, b)) = clip(self.lo, self.hi, p, self.w, r, (from, to)) else { return Ok(out) };
        let n = ((b - a) / stock.cell()).ceil();
        if !n.is_finite() || n > *reads as f64 {
            return Err(());
        }
        let n = n as usize;
        for j in 0..=n {
            let t = if n == 0 { a } else { a + (b - a) * (j as f64 / n as f64) };
            let c = Point3::new(p[0] + t * self.w[0], p[1] + t * self.w[1], p[2] + t * self.w[2]);
            let (all, inner) = ring_least(stock, c, self.uv, r, core, reads)?;
            out = (out.0.min(all), out.1.min(inner));
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "posed_tests.rs"]
mod tests;
